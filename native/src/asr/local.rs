//! Only subprocesses launched here enter a kill-on-close Windows Job Object.
//! Both channels share one model while keeping separate recognition sessions.
use super::{dsp::pcm16, Stop, WhisperLanguage};
use crate::data::{home, resources};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    env,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::Ordering,
        mpsc::{self, Receiver, Sender},
        Arc, Mutex, TryLockError, Weak,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::{JobObjects::*, Threading::CREATE_NO_WINDOW};

const FAILED: &str =
    "本地模型启动失败，请检查 Python 环境、依赖和模型缓存 · Check Python, packages and model cache";
const DECODE_ERROR: &str = "本地识别失败，请重新开启 · Local inference failed. Restart input.";
const EXTERNAL_PORT: u16 = 10097;
const SCRIPT: &str = include_str!("whisper.py");

#[derive(Copy, Clone, PartialEq, Debug)]
pub(super) enum Model {
    Nano,
    Paraformer,
    Moss,
    Whisper,
}
impl Model {
    pub fn parse(id: &str) -> Result<Self, String> {
        match id {
            "fun-asr-nano" => Ok(Self::Nano),
            "paraformer-zh-streaming" => Ok(Self::Paraformer),
            "moss-transcribe-diarize" => Ok(Self::Moss),
            _ => Err("未知本地模型 · Unknown local model".into()),
        }
    }
    fn python(self, explicit: &str) -> Result<PathBuf, String> {
        let (variable, venv, conda) = match self {
            Self::Moss => ("MC_MOSS_PYTHON", ".venv-moss", "moss-asr"),
            Self::Whisper => ("MC_WHISPER_PYTHON", ".venv-whisper", "whisper"),
            _ => ("MC_FUNASR_PYTHON", ".venv", "funasr"),
        };
        let selected = explicit.trim().trim_matches('"');
        if !selected.is_empty() {
            return Ok(selected.into());
        }
        if let Some(python) = env::var_os(variable).filter(|p| !p.is_empty()) {
            return Ok(python.into());
        }
        [
            resources().join(venv).join("Scripts/python.exe"),
            PathBuf::from("C:/ProgramData/miniconda3/envs")
                .join(conda)
                .join("python.exe"),
            PathBuf::from("C:/ProgramData/miniconda3/python.exe"),
        ]
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| "请指定 Python 解释器 · Select python.exe".into())
    }
}

fn job(child: &Child) -> Result<OwnedHandle, String> {
    // OwnedHandle closes the last job handle on normal shutdown. Windows
    // closes it on process exit too, including a crash or forced app exit.
    unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw.is_null() {
            return Err(FAILED.into());
        }
        let handle = OwnedHandle::from_raw_handle(raw);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&limits) as u32,
        ) == 0
            || AssignProcessToJobObject(raw, child.as_raw_handle()) == 0
        {
            return Err(FAILED.into());
        }
        Ok(handle)
    }
}

struct Process {
    child: Child,
    _job: OwnedHandle,
    input: Option<Sender<String>>,
    output: Receiver<String>,
    device: String,
    healthy: bool,
}
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Process {
    fn spawn(mut command: Command, model: Model, stop: &Stop) -> Result<Self, String> {
        let whisper = model == Model::Whisper;
        let mut child = command
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(if whisper {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(if cfg!(test) {
                Stdio::inherit()
            } else {
                Stdio::null()
            })
            .spawn()
            .map_err(|_| "无法启动本地模型，请检查 Python 路径 · Cannot run Python")?;
        let guard = job(&child).inspect_err(|_| {
            let _ = child.kill();
            let _ = child.wait();
        })?;
        let stdout = child.stdout.take().unwrap();
        let marker = match model {
            Model::Whisper => "MC_WHISPER ",
            Model::Moss => "MOSS_ASR_READY ",
            _ => "FUNASR_READY ",
        };
        let (tx, output) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(payload) = line.strip_prefix(marker) {
                    if tx.send(payload.to_string()).is_err() {
                        break;
                    }
                }
            }
        });
        // A stuck worker must not block the caller in a full Windows pipe.
        let input = child.stdin.take().map(|mut stdin| {
            let (tx, rx) = mpsc::channel::<String>();
            thread::spawn(move || {
                for line in rx {
                    if writeln!(stdin, "{line}").is_err() {
                        break;
                    }
                }
            });
            tx
        });
        let mut proc = Self {
            child,
            _job: guard,
            input,
            output,
            device: String::new(),
            healthy: true,
        };
        let deadline = Instant::now() + Duration::from_secs(900);
        while Instant::now() < deadline && !stop.load(Ordering::Acquire) {
            match proc.output.recv_timeout(Duration::from_millis(100)) {
                Ok(line) => {
                    if whisper {
                        let value: Value = serde_json::from_str(&line).map_err(|_| FAILED)?;
                        proc.device = value["ready"].as_str().ok_or(FAILED)?.to_owned();
                    }
                    return Ok(proc);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => return Err(format!("{FAILED} ({model:?})")),
            }
        }
        Err("本地模型启动超时或已取消 · Local model startup timeout or cancellation".into())
    }
    fn transcribe(
        &mut self,
        pcm: &[f32],
        fixed: Option<&str>,
        history: &mut WhisperLanguage,
    ) -> Result<String, String> {
        if !self.healthy {
            return Err(DECODE_ERROR.into());
        }
        self.healthy = false;
        let request =
            json!({"language":fixed,"prior":history.0,"audio":STANDARD.encode(pcm16(pcm))});
        self.input
            .as_ref()
            .ok_or(DECODE_ERROR)?
            .send(request.to_string())
            .map_err(|_| DECODE_ERROR)?;
        let line = self
            .output
            .recv_timeout(Duration::from_secs(60))
            .map_err(|_| DECODE_ERROR)?;
        let reply: Value = serde_json::from_str(&line).map_err(|_| DECODE_ERROR)?;
        let text = reply["text"].as_str().ok_or(DECODE_ERROR)?;
        history.observe(fixed, reply["language"].as_str().unwrap_or_default());
        self.device = reply["device"].as_str().unwrap_or("cpu").to_owned();
        self.healthy = true;
        Ok(text.to_owned())
    }
}

pub(super) struct Host {
    model: Model,
    interpreter: String,
    pub port: u16,
    process: Option<Mutex<Process>>,
}
static HOSTS: Mutex<Vec<Weak<Host>>> = Mutex::new(Vec::new());
impl Host {
    pub fn acquire(model: Model, python: &str, stop: &Stop) -> Result<Arc<Self>, String> {
        // Serialize model startup, but let a waiting second channel cancel.
        let mut hosts = loop {
            if stop.load(Ordering::Acquire) {
                return Err(FAILED.into());
            }
            match HOSTS.try_lock() {
                Ok(lock) => break lock,
                Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(50)),
                Err(TryLockError::Poisoned(_)) => return Err(FAILED.into()),
            }
        };
        hosts.retain(|h| h.strong_count() > 0);
        if let Some(host) = hosts
            .iter()
            .filter_map(Weak::upgrade)
            .find(|h| h.model == model && h.interpreter == python)
        {
            return Ok(host);
        }
        let mut host = Self {
            model,
            interpreter: python.to_owned(),
            port: 0,
            process: None,
        };
        // Legacy manually managed sidecar. Never assign it to our job or kill it.
        if !cfg!(test)
            && model != Model::Whisper
            && TcpStream::connect_timeout(
                &([127, 0, 0, 1], EXTERNAL_PORT).into(),
                Duration::from_millis(300),
            )
            .is_ok()
        {
            host.port = EXTERNAL_PORT;
        } else {
            let root = resources();
            let mut cmd = Command::new(model.python(python)?);
            cmd.current_dir(&root).args(["-B", "-u", "-X", "utf8"]);
            #[cfg(test)]
            cmd.args(["-c", include_str!("offline_test.py")]);
            if model == Model::Whisper {
                cmd.args(["-c", SCRIPT]).arg(home().join("models/whisper"));
            } else {
                let port = TcpListener::bind(("127.0.0.1", 0))
                    .and_then(|s| s.local_addr())
                    .map_err(|_| FAILED)?
                    .port();
                host.port = port;
                let tools = root.join("tools");
                if model == Model::Moss {
                    cmd.arg(tools.join("moss_asr_server.py"))
                        .arg("--device")
                        .arg(env::var("MC_MOSS_DEVICE").unwrap_or_else(|_| "auto".into()));
                    if env::var_os("HF_HUB_DISABLE_XET").is_none() {
                        cmd.env("HF_HUB_DISABLE_XET", "1");
                    }
                } else {
                    cmd.arg(tools.join("funasr_stream_server.py")).args([
                        "--model",
                        if model == Model::Nano {
                            "nano"
                        } else {
                            "paraformer"
                        },
                        "--device",
                        "auto",
                    ]);
                }
                cmd.args(["--host", "127.0.0.1", "--port"])
                    .arg(port.to_string());
            }
            host.process = Some(Mutex::new(Process::spawn(cmd, model, stop)?));
        }
        let host = Arc::new(host);
        hosts.push(Arc::downgrade(&host));
        Ok(host)
    }
    pub fn device(&self) -> String {
        self.process
            .as_ref()
            .and_then(|p| p.lock().ok())
            .map(|p| p.device.clone())
            .unwrap_or_default()
    }
    pub fn transcribe(
        &self,
        pcm: &[f32],
        lang: &str,
        partial: bool,
        history: &mut WhisperLanguage,
    ) -> Result<Option<String>, String> {
        let proc = self.process.as_ref().ok_or(DECODE_ERROR)?;
        let mut guard = if partial {
            let Ok(guard) = proc.try_lock() else {
                return Ok(None);
            };
            guard
        } else {
            proc.lock().map_err(|_| DECODE_ERROR)?
        };
        let fixed = history.fixed(lang, partial, pcm.len());
        guard.transcribe(pcm, fixed, history).map(Some)
    }
}
