//! Only subprocesses launched here enter a kill-on-close Windows Job Object.
//! Both channels share one model while keeping separate recognition sessions.
use super::{dsp::pcm16, Stop, WhisperLanguage};
use crate::data::{home, resources};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
#[cfg(windows)]
use std::os::windows::{io::OwnedHandle, process::CommandExt};
use std::{
    env,
    io::{BufRead, BufReader, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::Ordering,
        mpsc::{self, Receiver, Sender},
        Arc, Mutex, TryLockError, Weak,
    },
    thread,
    time::{Duration, Instant},
};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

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
    fn installer_model(self) -> crate::asr_install::Model {
        match self {
            Self::Nano => crate::asr_install::Model::Nano,
            Self::Paraformer => crate::asr_install::Model::Paraformer,
            Self::Moss => crate::asr_install::Model::Moss,
            Self::Whisper => crate::asr_install::Model::Whisper,
        }
    }
    pub(super) fn python(self, explicit: &str) -> Result<PathBuf, String> {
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
        if let Some(python) = crate::asr_install::python(self.installer_model()) {
            return Ok(python);
        }
        #[cfg(target_os = "macos")]
        {
            let mut paths = vec![
                resources().join(venv).join("bin/python3"),
                home().join(venv).join("bin/python3"),
            ];
            for base in [
                PathBuf::from(env::var_os("HOME").unwrap_or_default()),
                PathBuf::from("/opt"),
                PathBuf::from("/usr/local"),
            ] {
                for install in ["miniconda3", "anaconda3", "miniforge3", ".conda"] {
                    paths.push(
                        base.join(install)
                            .join("envs")
                            .join(conda)
                            .join("bin/python"),
                    );
                }
            }
            paths.into_iter().find(|p| p.is_file()).ok_or_else(|| {
                "请选择已安装识别依赖的 Python · Select a Python environment with ASR packages."
                    .into()
            })
        }
        #[cfg(windows)]
        {
            let system = PathBuf::from("C:/ProgramData/miniconda3");
            let mut candidates = vec![
                resources().join(venv).join("Scripts/python.exe"),
                system.join("envs").join(conda).join("python.exe"),
            ];
            // Shortcuts launched from Explorer often have no active conda env.
            for base in ["USERPROFILE", "LOCALAPPDATA"]
                .into_iter()
                .filter_map(env::var_os)
            {
                for install in ["miniconda3", "anaconda3", ".conda"] {
                    candidates.push(
                        PathBuf::from(&base)
                            .join(install)
                            .join("envs")
                            .join(conda)
                            .join("python.exe"),
                    );
                }
            }
            candidates.push(system.join("python.exe"));
            candidates
                .into_iter()
                .find(|p| p.is_file())
                .ok_or_else(|| "请指定 Python 解释器 · Select python.exe".into())
        }
    }
}

fn python_command(python: &Path) -> Command {
    let mut cmd = Command::new(python);
    // Resolve native dependencies against the selected interpreter, even if
    // the GUI inherited a different conda environment. Only the child changes.
    #[cfg(windows)]
    if let Some(env_dir) = python.parent().filter(|p| p.is_absolute()) {
        let dlls = env_dir.join("Library/bin");
        if dlls.is_dir() && env_dir.join("conda-meta").is_dir() {
            let path = env::var_os("PATH").unwrap_or_default();
            let dirs = [env_dir.to_owned(), dlls, env_dir.join("Scripts")];
            if let Ok(path) = env::join_paths(dirs.into_iter().chain(env::split_paths(&path))) {
                cmd.env("PATH", path);
            }
        }
    }
    cmd.env("MC_ASR_PREFER_CACHE", "1");
    if env::var("MC_ASR_OFFLINE").as_deref() == Ok("1") || cfg!(test) {
        cmd.env("MC_ASR_OFFLINE", "1")
            .env("HF_HUB_OFFLINE", "1")
            .env("TRANSFORMERS_OFFLINE", "1")
            .env("HF_HUB_DISABLE_TELEMETRY", "1");
    }
    cmd
}

fn ready_port(url: &str) -> Result<u16, String> {
    url.trim()
        .strip_prefix("ws://127.0.0.1:")
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|p| *p != 0)
        .ok_or_else(|| FAILED.into())
}

struct Process {
    child: Child,
    #[cfg(windows)]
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
    fn spawn(
        mut command: Command,
        model: Model,
        stop: &Stop,
        diagnostic: bool,
    ) -> Result<(Self, u16), String> {
        let whisper = model == Model::Whisper;
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        let mut child = command
            .stdin(if whisper {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(if cfg!(test) || diagnostic {
                Stdio::inherit()
            } else {
                Stdio::null()
            })
            .spawn()
            .map_err(|_| "无法启动本地模型，请检查 Python 路径 · Cannot run Python")?;
        #[cfg(windows)]
        let guard = crate::child_job::attach(&child)
            .map_err(|_| FAILED.to_owned())
            .inspect_err(|_| {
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
            for bytes in BufReader::new(stdout).split(b'\n').map_while(Result::ok) {
                let Ok(line) = std::str::from_utf8(&bytes) else {
                    continue;
                };
                if let Some(payload) = line.strip_prefix(marker) {
                    if tx.send(payload.trim_end().to_string()).is_err() {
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
            #[cfg(windows)]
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
                    let port = if whisper {
                        let value: Value = serde_json::from_str(&line).map_err(|_| FAILED)?;
                        proc.device = value["ready"].as_str().ok_or(FAILED)?.to_owned();
                        0
                    } else {
                        ready_port(&line)?
                    };
                    return Ok((proc, port));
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
    fn usable(&self) -> bool {
        let Some(proc) = &self.process else {
            return true;
        };
        match proc.try_lock() {
            Ok(mut proc) => proc.healthy && matches!(proc.child.try_wait(), Ok(None)),
            Err(TryLockError::WouldBlock) => true,
            Err(TryLockError::Poisoned(_)) => false,
        }
    }
    pub fn acquire(model: Model, python: &str, stop: &Stop) -> Result<Arc<Self>, String> {
        Self::acquire_inner(model, python, stop, false)
    }
    pub(super) fn acquire_verified(
        model: Model,
        python: &str,
        stop: &Stop,
    ) -> Result<Arc<Self>, String> {
        Self::acquire_inner(model, python, stop, true)
    }
    fn acquire_inner(
        model: Model,
        python: &str,
        stop: &Stop,
        verify_owned: bool,
    ) -> Result<Arc<Self>, String> {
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
            .find(|h| !verify_owned && h.model == model && h.interpreter == python && h.usable())
        {
            return Ok(host);
        }
        let mut host = Self {
            model,
            interpreter: python.to_owned(),
            port: 0,
            process: None,
        };
        let interpreter = model.python(python);
        let managed = interpreter
            .as_ref()
            .is_ok_and(|p| crate::asr_install::is_managed_python(p));
        // Legacy manually managed sidecar. Never assign it to our job or kill it.
        if !cfg!(test)
            && !verify_owned
            && !managed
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
            let mut cmd = python_command(&interpreter?);
            // The mirror cache is a native app-owned path, not an arbitrary
            // environment override. It exists only after an explicit verified mirror download.
            cmd.env_remove("MC_ASR_VERIFIED_MODEL_DIR");
            if let Some(dir) = crate::asr_install::verified_mirror_dir(model.installer_model()) {
                cmd.env("MC_ASR_VERIFIED_MODEL_DIR", dir);
            }
            if verify_owned || managed {
                cmd.env("MC_ASR_OFFLINE", "1")
                    .env("HF_HUB_OFFLINE", "1")
                    .env("TRANSFORMERS_OFFLINE", "1")
                    .env("HF_HUB_DISABLE_IMPLICIT_TOKEN", "1")
                    .env("HF_HUB_DISABLE_TELEMETRY", "1")
                    .env("PYTHONNOUSERSITE", "1")
                    .env_remove("HF_TOKEN")
                    .env_remove("HUGGING_FACE_HUB_TOKEN")
                    .env_remove("PYTHONHOME")
                    .env_remove("PYTHONPATH");
            }
            cmd.current_dir(&root).args(["-B", "-u", "-X", "utf8"]);
            #[cfg(test)]
            cmd.args(["-c", include_str!("offline_test.py")]);
            if model == Model::Whisper {
                cmd.args(["-c", SCRIPT]).arg(home().join("models/whisper"));
            } else {
                let tools = root.join("tools");
                let script = tools.join(if model == Model::Moss {
                    "moss_asr_server.py"
                } else {
                    "funasr_stream_server.py"
                });
                if !script.is_file() {
                    return Err("本地识别组件缺失，请保留安装包中的 tools 目录 · Local ASR script missing. Keep the packaged tools folder.".into());
                }
                cmd.arg(script);
                if model == Model::Moss {
                    cmd.arg("--device")
                        .arg(env::var("MC_MOSS_DEVICE").unwrap_or_else(|_| "auto".into()));
                    if env::var_os("HF_HUB_DISABLE_XET").is_none() {
                        cmd.env("HF_HUB_DISABLE_XET", "1");
                    }
                } else {
                    cmd.args([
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
                // Let the OS allocate a port at bind time, after the model is
                // warm. Reserving and releasing a port before load races any
                // process starting while the model downloads.
                cmd.args(["--host", "127.0.0.1", "--port", "0"]);
            }
            let (process, port) = Process::spawn(cmd, model, stop, verify_owned)?;
            host.port = port;
            host.process = Some(Mutex::new(process));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_ready_message_requires_assigned_loopback_port() {
        assert_eq!(ready_port("ws://127.0.0.1:49152\r"), Ok(49152));
        for invalid in [
            "ws://127.0.0.1:0",
            "ws://127.0.0.1:65536",
            "ws://127.0.0.1:9/path",
            "ws://127.0.0.1:9@other:80",
            "ws://0.0.0.0:49152",
            "ws://127.0.0.2:49152",
        ] {
            assert!(ready_port(invalid).is_err());
        }
    }
}
