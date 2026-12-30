//! Opt-in installation of isolated, user-owned local ASR runtimes.
//! No installer work runs at startup. A receipt is written only after the
//! actual native local ASR path transcribes a bundled sample offline.
use crate::data::home;
use ring::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const RELEASE: &str = "20261215";
const PY_VERSION: &str = "3.11.18";
const PREFETCH: &str = include_str!("asr/prefetch.py");
const PY_INDEX: &str = "https://pypi.org/simple";
const PREFIX: &str = "asr-runtime-v1";

type Result<T> = std::result::Result<T, &'static str>;
type Stop = Arc<AtomicBool>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Nano,
    Paraformer,
    Whisper,
    Moss,
}
impl Model {
    pub fn from_route(backend: &str, local_model: &str) -> Option<Self> {
        match (backend, local_model) {
            ("local", _) => Some(Self::Whisper),
            ("local-realtime", "fun-asr-nano") => Some(Self::Nano),
            ("local-realtime", "paraformer-zh-streaming") => Some(Self::Paraformer),
            ("local-realtime", "moss-transcribe-diarize") => Some(Self::Moss),
            _ => None,
        }
    }
    pub fn parse(id: &str) -> Option<Self> {
        [Self::Nano, Self::Paraformer, Self::Whisper, Self::Moss]
            .into_iter()
            .find(|m| m.id() == id)
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Nano => "fun-asr-nano",
            Self::Paraformer => "paraformer-zh-streaming",
            Self::Whisper => "whisper",
            Self::Moss => "moss-transcribe-diarize",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Nano => "Fun-ASR-Nano",
            Self::Paraformer => "Paraformer",
            Self::Whisper => "Whisper large-v3-turbo",
            Self::Moss => "MOSS 0.9B",
        }
    }
    fn group(self) -> &'static str {
        match self {
            Self::Nano | Self::Paraformer => "funasr",
            Self::Whisper => "whisper",
            Self::Moss => "moss",
        }
    }
    pub fn supports_mirror(self) -> bool {
        matches!(self, Self::Nano | Self::Paraformer)
    }
    fn mirror_revision(self) -> Option<&'static str> {
        match self {
            Self::Nano => Some("20f42c348597488bb9f5a11f1bae073b6b14a440"),
            Self::Paraformer => Some("609a2e83fe06c4db306c117e908b7bccbfade6f6"),
            _ => None,
        }
    }
    pub fn automatic_supported(self) -> bool {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("windows", "x86_64") | ("macos", "aarch64") => true,
            ("macos", "x86_64") => self == Self::Whisper,
            _ => false,
        }
    }
    pub fn custom_whisper(self) -> bool {
        self == Self::Whisper
            && std::env::var_os("MC_WHISPER_MODEL")
                .is_some_and(|v| !v.is_empty() && v != "large-v3-turbo")
    }
}

struct Bootstrap {
    target: &'static str,
    sha: &'static str,
    length: u64,
}
fn bootstrap() -> Option<Bootstrap> {
    let (target, sha, length) = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => (
            "x86_64-pc-windows-msvc",
            "5a58e2f6b1dae96d8c6494b9d6452ef428498a6513a6097a157a6569f7aeb489",
            49197934,
        ),
        ("macos", "aarch64") => (
            "aarch64-apple-darwin",
            "d9fcb9ccd4e3bc66bc775bdf595789bc5bd1a12716d2742a0f071e7f8502446f",
            24648928,
        ),
        ("macos", "x86_64") => (
            "x86_64-apple-darwin",
            "7131faaefc67e6ac91fe6358c332997b1978e8bffc4d7f876f6c4cc9405b9be3",
            24366721,
        ),
        _ => return None,
    };
    Some(Bootstrap {
        target,
        sha,
        length,
    })
}
impl Bootstrap {
    fn url(&self) -> String {
        format!("https://github.com/astral-sh/python-build-standalone/releases/download/{RELEASE}/cpython-{PY_VERSION}%2B{RELEASE}-{}-install_only.tar.gz", self.target)
    }
}
fn root() -> PathBuf {
    home().join(PREFIX)
}
fn mirror_dir(model: Model) -> PathBuf {
    root().join("mirror-cache").join(model.id())
}
/// Only the fixed app-managed cache can be exposed to the normal sidecar.
/// The installer publishes this marker after verifying every required
/// file against the fixed upstream checkpoint content hashes.
pub(crate) fn verified_mirror_dir(model: Model) -> Option<PathBuf> {
    let revision = model.mirror_revision()?;
    let dir = mirror_dir(model);
    let path = dir.join(".mc-verified-revision");
    if fs::read_to_string(path).ok()?.trim() == revision {
        Some(dir)
    } else {
        None
    }
}

fn python_in(dir: &Path) -> PathBuf {
    if cfg!(windows) {
        dir.join("python/python.exe")
    } else {
        dir.join("python/bin/python3")
    }
}
fn valid_generation(value: &str) -> bool {
    uuid::Uuid::parse_str(value).is_ok_and(|id| id.to_string() == value)
}

#[derive(Serialize, Deserialize)]
struct Receipt {
    generation: String,
    model: String,
    version: String,
}

fn ready_dir(model: Model) -> PathBuf {
    root().join("ready").join(model.id())
}

/// A receipt contains a generation ID, not an arbitrary executable path.
pub fn python(model: Model) -> Option<PathBuf> {
    let mut receipts = fs::read_dir(ready_dir(model))
        .ok()?
        .filter_map(std::result::Result::ok)
        .collect::<Vec<_>>();
    receipts.sort_by_key(|r| std::cmp::Reverse(r.file_name()));
    for entry in receipts {
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let Ok(bytes) = fs::read(entry.path()) else {
            continue;
        };
        if bytes.len() > 4096 {
            continue;
        }
        let Ok(receipt) = serde_json::from_slice::<Receipt>(&bytes) else {
            continue;
        };
        if receipt.model != model.id()
            || receipt.version != PY_VERSION
            || !valid_generation(&receipt.generation)
        {
            continue;
        }
        let candidate = python_in(&root().join(model.group()).join(receipt.generation));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
pub fn is_managed_python(path: &Path) -> bool {
    // Only application-managed generations may trigger the stricter owned
    // sidecar path. Never rely on a writable receipt's arbitrary pathname.
    path.strip_prefix(root()).is_ok_and(|p| {
        let parts = p
            .components()
            .map(|c| c.as_os_str().to_str().unwrap_or(""))
            .collect::<Vec<_>>();
        parts.len() == (if cfg!(windows) { 4 } else { 5 })
            && matches!(parts[0], "funasr" | "whisper" | "moss")
            && valid_generation(parts[1])
            && parts[2] == "python"
            && if cfg!(windows) {
                parts[3] == "python.exe"
            } else {
                parts[3] == "bin" && parts[4] == "python3"
            }
    })
}
fn publish(model: Model, generation: &str) -> Result<()> {
    let dir = ready_dir(model);
    fs::create_dir_all(&dir).map_err(|_| "WRITE_RECEIPT")?;
    let receipt = Receipt {
        model: model.id().into(),
        generation: generation.into(),
        version: PY_VERSION.into(),
    };
    let stamp = format!("{:020}-{}", crate::data::now(), uuid::Uuid::new_v4());
    let tmp = dir.join(format!(".{stamp}.tmp"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|_| "WRITE_RECEIPT")?;
    file.write_all(&serde_json::to_vec(&receipt).map_err(|_| "WRITE_RECEIPT")?)
        .and_then(|_| file.sync_all())
        .map_err(|_| "WRITE_RECEIPT")?;
    drop(file);
    fs::rename(tmp, dir.join(format!("{stamp}.json"))).map_err(|_| "WRITE_RECEIPT")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Existing,
    Python,
    Unpack,
    Dependencies,
    Gpu,
    Weights,
    WeightsMirror,
    Test,
}
#[derive(Debug)]
pub enum State {
    Idle,
    Busy(Phase, Option<(u64, u64)>),
    Ready(PathBuf),
    Failed(&'static str),
    Cancelled,
}
enum Event {
    Progress(Phase, Option<(u64, u64)>),
    End(Result<PathBuf>),
}
pub struct Install {
    pub state: State,
    pub model: Option<Model>,
    pub cpu_only: bool,
    pub prefer_mirror: bool,
    task: Option<(Stop, Receiver<Event>, JoinHandle<()>)>,
}
impl Default for Install {
    fn default() -> Self {
        Self {
            state: State::Idle,
            model: None,
            cpu_only: false,
            prefer_mirror: false,
            task: None,
        }
    }
}
impl Install {
    pub fn running(&self) -> bool {
        self.task.is_some()
    }
    pub fn start(&mut self, model: Model, existing: String) {
        if self.running() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let (tx, rx) = mpsc::channel();
        let cpu = self.cpu_only;
        let prefer_mirror = self.prefer_mirror && model.supports_mirror();
        self.model = Some(model);
        self.state = State::Busy(Phase::Existing, None);
        match thread::Builder::new()
            .name("local-asr-install".into())
            .spawn(move || {
                let outcome = std::panic::catch_unwind(|| {
                    install(model, existing, cpu, prefer_mirror, &worker_stop, &tx)
                })
                .unwrap_or(Err("INSTALL_ERROR"));
                let _ = tx.send(Event::End(outcome));
            }) {
            Ok(handle) => self.task = Some((stop, rx, handle)),
            Err(_) => self.state = State::Failed("INSTALL_ERROR"),
        }
    }
    pub fn poll(&mut self) {
        let Some((_, rx, _)) = self.task.as_ref() else {
            return;
        };
        loop {
            match rx.try_recv() {
                Ok(Event::Progress(phase, bytes)) => self.state = State::Busy(phase, bytes),
                Ok(Event::End(result)) => {
                    self.state = match result {
                        Ok(p) => State::Ready(p),
                        Err("CANCELLED") => State::Cancelled,
                        Err(e) => State::Failed(e),
                    };
                    if let Some((_, _, h)) = self.task.take() {
                        let _ = h.join();
                    }
                    return;
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.state = State::Failed("INSTALL_ERROR");
                    if let Some((_, _, h)) = self.task.take() {
                        let _ = h.join();
                    }
                    return;
                }
            }
        }
    }
    pub fn cancel(&self) {
        if let Some((stop, _, _)) = self.task.as_ref() {
            stop.store(true, Ordering::Release);
        }
    }
}
impl Drop for Install {
    fn drop(&mut self) {
        self.cancel();
        if let Some((_, _, h)) = self.task.take() {
            let _ = h.join();
        }
    }
}
/// Explicit opt-in developer/CI entry point; uses precisely the same worker
/// as Settings. No work is ever started by a normal application launch.
pub fn install_for_test(model: Model, cpu_only: bool, prefer_mirror: bool) -> Result<PathBuf> {
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, _rx) = mpsc::channel();
    install(
        model,
        String::new(),
        cpu_only,
        prefer_mirror && model.supports_mirror(),
        &stop,
        &tx,
    )
}

fn cancelled(stop: &Stop) -> Result<()> {
    if stop.load(Ordering::Acquire) {
        Err("CANCELLED")
    } else {
        Ok(())
    }
}
fn progress(tx: &Sender<Event>, phase: Phase) {
    let _ = tx.send(Event::Progress(phase, None));
}

struct Generation {
    path: PathBuf,
    keep: bool,
}
impl Drop for Generation {
    fn drop(&mut self) {
        // Only delete the new generation we created, never an existing
        // environment, settings, user model cache or active generation.
        if !self.keep {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

fn command(program: &Path) -> Command {
    let mut c = Command::new(program);
    c.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    c
}
fn kill_group(child: &mut std::process::Child) {
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("/bin/kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}
fn run(mut cmd: Command, stop: &Stop, log: &Path, seconds: u64, error: &'static str) -> Result<()> {
    cancelled(stop)?;
    let output = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .map_err(|_| "LOG_WRITE")?;
    let stderr = output.try_clone().map_err(|_| "LOG_WRITE")?;
    let mut child = cmd
        .stdout(Stdio::from(output))
        .stderr(Stdio::from(stderr))
        .spawn()
        .map_err(|_| error)?;
    #[cfg(windows)]
    let _job = crate::child_job::attach(&child).map_err(|_| {
        kill_group(&mut child);
        error
    })?;
    let end = Instant::now() + Duration::from_secs(seconds);
    loop {
        if let Err(e) = cancelled(stop) {
            kill_group(&mut child);
            return Err(e);
        }
        if Instant::now() >= end {
            kill_group(&mut child);
            return Err(error);
        }
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => return Err(error),
            Ok(None) => thread::sleep(Duration::from_millis(100)),
            Err(_) => {
                kill_group(&mut child);
                return Err(error);
            }
        }
    }
}

async fn cancellation(stop: &Stop) {
    while !stop.load(Ordering::Acquire) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
fn fetch_bootstrap(asset: Bootstrap, dest: &Path, stop: &Stop, tx: &Sender<Event>) -> Result<()> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "PY_DOWNLOAD")?;
    rt.block_on(async {
        let client = reqwest::Client::builder()
            .https_only(true)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(600))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|_| "PY_DOWNLOAD")?;
        let mut answer = tokio::select! {
            _ = cancellation(stop) => return Err("CANCELLED"),
            res = client.get(asset.url()).send() => res.map_err(|_| "PY_DOWNLOAD")?,
        };
        if !answer.status().is_success()
            || answer.content_length().is_some_and(|n| n != asset.length)
        {
            return Err("PY_DOWNLOAD");
        }
        let mut file = File::create(dest).map_err(|_| "DISK_WRITE")?;
        let mut sha = Context::new(&SHA256);
        let mut done = 0_u64;
        let mut previous = 0_u64;
        loop {
            let chunk = tokio::select! {
                _ = cancellation(stop) => return Err("CANCELLED"),
                res = answer.chunk() => res.map_err(|_| "PY_DOWNLOAD")?,
            };
            let Some(chunk) = chunk else {
                break;
            };
            done += chunk.len() as u64;
            if done > asset.length {
                return Err("PY_CHECKSUM");
            }
            file.write_all(&chunk).map_err(|_| "DISK_WRITE")?;
            sha.update(&chunk);
            if done - previous >= 1024 * 1024 || done == asset.length {
                let _ = tx.send(Event::Progress(Phase::Python, Some((done, asset.length))));
                previous = done;
            }
        }
        let hash: String = sha
            .finish()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if done != asset.length || hash != asset.sha {
            return Err("PY_CHECKSUM");
        }
        Ok(())
    })
}
fn tar_program() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
            .join("System32/tar.exe")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/usr/bin/tar")
    }
}
fn pip(python: &Path) -> Command {
    let mut c = command(python);
    child_env(&mut c);
    c.env(
        "PIP_CONFIG_FILE",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
    );
    c.args([
        "-I",
        "-B",
        "-m",
        "pip",
        "--isolated",
        "--disable-pip-version-check",
        "--no-input",
        "install",
        "--no-cache-dir",
        "--index-url",
    ]);
    // The caller adds exactly one trusted index.
    c
}
fn child_env(c: &mut Command) {
    c.env("HF_HUB_DISABLE_IMPLICIT_TOKEN", "1")
        .env("HF_HUB_DISABLE_TELEMETRY", "1")
        .env("HF_HUB_DISABLE_XET", "1")
        .env("PYTHONNOUSERSITE", "1")
        .env_remove("HF_TOKEN")
        .env_remove("HUGGING_FACE_HUB_TOKEN")
        .env_remove("HF_ENDPOINT")
        .env_remove("MODELSCOPE_DOMAIN")
        .env_remove("PYTHONHOME")
        .env_remove("PYTHONPATH");
}
fn verify(model: Model, py: &Path, stop: &Stop, log: &Path) -> Result<()> {
    let exe = std::env::current_exe().map_err(|_| "VERIFY")?;
    let mut c = command(&exe);
    child_env(&mut c);
    c.arg("--verify-local-asr")
        .arg(model.id())
        .arg(py)
        .env("MC_ASR_OFFLINE", "1")
        .env("HF_HUB_OFFLINE", "1")
        .env("TRANSFORMERS_OFFLINE", "1");
    run(c, stop, log, 1200, "VERIFY")
}
fn fetch_weights(
    model: Model,
    py: &Path,
    prefer_mirror: bool,
    stop: &Stop,
    log: &Path,
    tx: &Sender<Event>,
) -> Result<()> {
    progress(
        tx,
        if prefer_mirror {
            Phase::WeightsMirror
        } else {
            Phase::Weights
        },
    );
    let mut c = command(py);
    child_env(&mut c);
    c.args(["-I", "-B", "-u", "-c", PREFETCH])
        .arg(model.id())
        .arg(home().join("models/whisper"))
        .arg(mirror_dir(model))
        .arg(if prefer_mirror { "mirror" } else { "default" });
    run(
        c,
        stop,
        log,
        7200,
        if prefer_mirror {
            "MIRROR_WEIGHTS"
        } else {
            "WEIGHTS"
        },
    )
}
fn use_nvidia() -> bool {
    if !cfg!(windows) {
        return false;
    }
    // RTX 50-series requires CUDA 12.8 or newer. Use only the official
    // system executable and bound the driver query (a wedged GPU may hang).
    let system = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let programs = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    let candidates = [
        system.join("System32/nvidia-smi.exe"),
        programs.join("NVIDIA Corporation/NVSMI/nvidia-smi.exe"),
    ];
    candidates.iter().filter(|p| p.is_file()).any(|p| {
        let Ok(mut child) = command(p)
            .args(["--query-gpu=driver_version", "--format=csv,noheader"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => {
                    return child
                        .wait_with_output()
                        .ok()
                        .map(|out| {
                            String::from_utf8_lossy(&out.stdout).lines().any(|line| {
                                line.trim()
                                    .split('.')
                                    .next()
                                    .and_then(|v| v.parse::<u32>().ok())
                                    .is_some_and(|v| v >= 570)
                            })
                        })
                        .unwrap_or(false);
                }
                Ok(None) if Instant::now() < until => thread::sleep(Duration::from_millis(50)),
                _ => {
                    kill_group(&mut child);
                    return false;
                }
            }
        }
    })
}

fn install_packages(
    model: Model,
    py: &Path,
    cpu: bool,
    stop: &Stop,
    log: &Path,
    tx: &Sender<Event>,
) -> Result<()> {
    progress(tx, Phase::Dependencies);
    if model == Model::Whisper {
        let mut c = pip(py);
        c.args([
            PY_INDEX,
            "--only-binary=:all:",
            "faster-whisper==1.2.1",
            "ctranslate2==4.7.1",
            "numpy==2.4.6",
            "huggingface-hub==0.36.0",
            "av==16.0.1",
            "onnxruntime==1.23.2",
        ]);
        return run(c, stop, log, 3600, "DEPENDENCIES");
    }
    let gpu = !cpu && use_nvidia();
    progress(tx, Phase::Gpu);
    let index = if cfg!(windows) {
        if gpu {
            "https://download.pytorch.org/whl/cu128"
        } else {
            "https://download.pytorch.org/whl/cpu"
        }
    } else {
        PY_INDEX
    };
    let mut c = pip(py);
    c.args([
        index,
        "--only-binary=:all:",
        "torch==2.11.0",
        "torchaudio==2.11.0",
    ]);
    run(
        c,
        stop,
        log,
        3600,
        if gpu {
            "GPU_DEPENDENCIES"
        } else {
            "DEPENDENCIES"
        },
    )?;
    progress(tx, Phase::Dependencies);
    let mut c = pip(py);
    c.arg(PY_INDEX);
    if model == Model::Moss {
        // This is the same reviewed upstream revision as the manual requirements.
        // Pin key binary dependencies to published CPython 3.11 wheels
        // for both Windows x64 and Apple Silicon. Newer PyAV/librosa
        // releases no longer support Python 3.11.
        c.args([
            "numpy==2.4.6", "websockets==16.1", "transformers==5.6.0",
            "tokenizers==0.22.2", "huggingface-hub==1.5.0",
            "av==16.0.1", "librosa==0.11.0", "numba==0.68.1", "llvmlite==0.50.0",
            "safetensors==0.8.0", "soundfile==0.14.0", "soxr==1.2.0",
            "moss-transcribe-diarize @ https://codeload.github.com/OpenMOSS/MOSS-Transcribe-Diarize/zip/40cf8549c6b5634ba36b7e817cf523b5ad400c2e#sha256=100c39db27db4957cdd7403c11ae22eeba166324920262a92412362a065e6d02",
        ]);
    } else {
        c.args([
            "funasr==1.3.14",
            "modelscope==1.38.1",
            "websockets==16.1",
            "numpy==2.4.6",
            "transformers==4.57.6",
        ]);
    }
    run(c, stop, log, 3600, "DEPENDENCIES")
}

fn disk_space(path: &Path, required: u64) -> Result<()> {
    // Conservative budget for the first installation, including scratch space
    // while pip unpacks large backend wheels. Existing runtime verification is
    // intentionally allowed without demanding unused installation space.
    #[cfg(windows)]
    let available = {
        use std::os::windows::ffi::OsStrExt;
        let wide = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();
        let mut free = 0_u64;
        let ok = unsafe {
            windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err("DISK_CHECK");
        }
        free
    };
    #[cfg(not(windows))]
    let available = {
        let result = Command::new("/bin/df")
            .arg("-Pk")
            .arg(path)
            .output()
            .map_err(|_| "DISK_CHECK")?;
        if !result.status.success() {
            return Err("DISK_CHECK");
        }
        String::from_utf8_lossy(&result.stdout)
            .lines()
            .last()
            .and_then(|line| line.split_whitespace().nth(3))
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or("DISK_CHECK")?
            .saturating_mul(1024)
    };
    if available < required {
        Err("INSUFFICIENT_DISK")
    } else {
        Ok(())
    }
}

fn install(
    model: Model,
    existing: String,
    cpu: bool,
    prefer_mirror: bool,
    stop: &Stop,
    tx: &Sender<Event>,
) -> Result<PathBuf> {
    if model.custom_whisper() {
        return Err("CUSTOM_MODEL");
    }
    cancelled(stop)?;
    let logs = root().join("logs");
    fs::create_dir_all(&logs).map_err(|_| "DISK_WRITE")?;
    let log = logs.join("last-install.log");
    File::create(&log).map_err(|_| "LOG_WRITE")?;
    let explicit = existing.trim().trim_matches('"');
    let mut candidates = Vec::new();
    if !explicit.is_empty() && Path::new(explicit).is_file() {
        candidates.push(PathBuf::from(explicit));
    }
    if let Some(p) = python(model) {
        if !candidates.contains(&p) {
            candidates.push(p);
        }
    }
    // The app's existing interpreter discovery is read-only. Do not pip
    // install into any user-supplied Python.
    if let Some(p) = crate::asr::existing_local_python(model.id()) {
        if !candidates.contains(&p) {
            candidates.push(p);
        }
    }
    for py in candidates {
        cancelled(stop)?;
        progress(tx, Phase::Existing);
        if verify(model, &py, stop, &log).is_ok() {
            cancelled(stop)?;
            return Ok(py);
        }
    }
    let sibling = match model {
        Model::Nano => Some(Model::Paraformer),
        Model::Paraformer => Some(Model::Nano),
        _ => None,
    };
    if let Some(py) = sibling.and_then(python) {
        if is_managed_python(&py) {
            let generation = py
                .strip_prefix(root())
                .ok()
                .and_then(|p| p.components().nth(1))
                .and_then(|c| c.as_os_str().to_str())
                .unwrap_or("")
                .to_owned();
            if valid_generation(&generation) {
                disk_space(&root(), 3_000_000_000)?;
                let reuse =
                    fetch_weights(model, &py, prefer_mirror, stop, &log, tx).and_then(|_| {
                        progress(tx, Phase::Test);
                        verify(model, &py, stop, &log)
                    });
                cancelled(stop)?;
                if reuse.is_ok() {
                    publish(model, &generation)?;
                    return Ok(py);
                }
            }
        }
    }
    if !model.automatic_supported() {
        return Err("UNSUPPORTED");
    }
    let required = match model {
        Model::Whisper => 6_000_000_000,
        _ if !cpu && use_nvidia() => 15_000_000_000,
        Model::Moss => 12_000_000_000,
        _ => 8_000_000_000,
    };
    disk_space(&root(), required)?;

    let asset = bootstrap().ok_or("UNSUPPORTED")?;
    let generation = uuid::Uuid::new_v4().to_string();
    let path = root().join(model.group()).join(&generation);
    fs::create_dir_all(path.parent().ok_or("DISK_WRITE")?).map_err(|_| "DISK_WRITE")?;
    fs::create_dir(&path).map_err(|_| "DISK_WRITE")?;
    let mut guard = Generation { path, keep: false };
    progress(tx, Phase::Python);
    let archive = guard.path.join("runtime.tar.gz");
    fetch_bootstrap(asset, &archive, stop, tx)?;
    progress(tx, Phase::Unpack);
    let mut c = command(&tar_program());
    c.arg("-xzf").arg(&archive).arg("-C").arg(&guard.path);
    run(c, stop, &log, 300, "PY_UNPACK")?;
    fs::remove_file(archive).map_err(|_| "DISK_WRITE")?;
    let py = python_in(&guard.path);
    if !py.is_file() {
        return Err("PY_UNPACK");
    }
    let mut c = command(&py);
    c.args(["-I", "-m", "ensurepip", "--upgrade"]);
    run(c, stop, &log, 300, "DEPENDENCIES")?;
    install_packages(model, &py, cpu, stop, &log, tx)?;
    fetch_weights(model, &py, prefer_mirror, stop, &log, tx)?;
    progress(tx, Phase::Test);
    verify(model, &py, stop, &log)?;
    cancelled(stop)?;
    publish(model, &generation)?;
    guard.keep = true;
    Ok(py)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_local_routes_and_safe_generation_ids() {
        assert_eq!(Model::from_route("local", ""), Some(Model::Whisper));
        assert_eq!(
            Model::from_route("local-realtime", "fun-asr-nano"),
            Some(Model::Nano)
        );
        assert!(Model::from_route("cloud", "fun-asr-nano").is_none());
        assert!(Model::parse("../whisper").is_none());
        assert!(!valid_generation("../../windows"));
        assert!(valid_generation("c3a7475b-77f3-4457-90c5-249bb01b957a"));
    }
    #[test]
    fn cancellation_is_checked_before_process_spawn() {
        let stop = Arc::new(AtomicBool::new(true));
        assert_eq!(cancelled(&stop), Err("CANCELLED"));
        assert_eq!(
            run(
                Command::new("unused"),
                &stop,
                Path::new("unused"),
                1,
                "TEST"
            ),
            Err("CANCELLED")
        );
    }
}
