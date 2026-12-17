//! Optional inference uses only local E5 assets. A busy, absent or failed
//! worker never prevents the caller from using the native lexical index.
use super::retrieval::Documents;
use crate::data::{home, resources, Config};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    env,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, sync_channel, RecvTimeoutError, Sender, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

type Matrix = Vec<Vec<f32>>;
type Job = (Vec<String>, Sender<Matrix>);
const SIZE: usize = 384;

pub(super) struct Model {
    pub id: String,
    worker: Child,
    jobs: SyncSender<Job>,
}

impl Drop for Model {
    fn drop(&mut self) {
        let _ = self.worker.kill();
        let _ = self.worker.wait();
    }
}

impl Model {
    pub fn open(cfg: &Config) -> Option<Self> {
        let dir = env::var_os("MC_E5_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join("models/rag"));
        let mut id = dir.to_str()?.to_owned();
        for file in ["tokenizer.json", "onnx/model_quantized.onnx"] {
            let meta = dir.join(file).metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            id.push_str(&format!("|{}:{:?}", meta.len(), meta.modified().ok()?));
        }
        let python = env::var_os("MC_E5_PYTHON")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                if cfg.python.trim().is_empty() {
                    resources().join(if cfg!(windows) {
                        "python/python.exe"
                    } else {
                        "python/bin/python3"
                    })
                } else {
                    PathBuf::from(cfg.python.trim().trim_matches('"'))
                }
            });
        if !python.is_absolute() || !python.is_file() || !dir.is_absolute() {
            return None;
        }
        let mut command = Command::new(python);
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        let mut worker = command
            .args(["-I", "-u", "-X", "utf8", "-c", include_str!("embed_e5.py")])
            .arg(dir)
            .env("TOKENIZERS_PARALLELISM", "false")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut input = worker.stdin.take()?;
        let mut output = BufReader::new(worker.stdout.take()?);
        let (jobs, rx) = sync_channel::<Job>(1);
        // Keep pipe I/O off the client thread. Replies are private per job, so
        // a late result from a cancelled request cannot satisfy the next one.
        thread::spawn(move || {
            for (batch, reply) in rx {
                if serde_json::to_writer(&mut input, &batch).is_err()
                    || input.write_all(b"\n").is_err()
                    || input.flush().is_err()
                {
                    break;
                }
                let mut line = String::new();
                if output.read_line(&mut line).is_err() {
                    break;
                }
                let Ok(vectors) = serde_json::from_str::<Matrix>(&line) else {
                    break;
                };
                if vectors.len() != batch.len()
                    || vectors
                        .iter()
                        .any(|v| v.len() != SIZE || v.iter().any(|n| !n.is_finite()))
                {
                    break;
                }
                let _ = reply.send(vectors);
            }
        });
        Some(Self { id, worker, jobs })
    }

    fn infer(
        &self,
        batch: Vec<String>,
        current: &impl Fn() -> bool,
        deadline: Instant,
    ) -> Option<Matrix> {
        if !current() || Instant::now() >= deadline {
            return None;
        }
        let (tx, rx) = channel();
        self.jobs.try_send((batch, tx)).ok()?;
        while current() {
            let wait = deadline
                .checked_duration_since(Instant::now())?
                .min(Duration::from_millis(30));
            match rx.recv_timeout(wait) {
                Ok(matrix) => return Some(matrix),
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        None
    }

    pub fn index(
        &self,
        docs: &mut Documents,
        old_id: Option<&str>,
        current: &impl Fn() -> bool,
        mut progress: impl FnMut(usize, usize),
    ) -> bool {
        let changed = old_id != Some(&self.id);
        let mut pending = docs
            .values_mut()
            .flat_map(|d| &mut d.chunks)
            .filter(|c| changed || c.vector.len() != SIZE)
            .collect::<Vec<_>>();
        let deadline = || Instant::now() + Duration::from_secs(45);
        if pending.is_empty() {
            // Validate the worker even on a complete cache hit.
            return self
                .infer(vec!["query: ok".into()], current, deadline())
                .is_some();
        }
        let total = pending.len();
        progress(0, total);
        for (i, batch) in pending.chunks_mut(8).enumerate() {
            let texts = batch
                .iter()
                .map(|c| format!("passage: {}", c.text))
                .collect();
            let Some(matrix) = self.infer(texts, current, deadline()) else {
                return false;
            };
            for (chunk, vector) in batch.iter_mut().zip(matrix) {
                chunk.vector = vector;
            }
            progress(i * 8 + batch.len(), total);
        }
        true
    }

    pub fn query(&self, q: &str, cancel: &AtomicBool, deadline: Instant) -> Option<Vec<f32>> {
        self.infer(
            vec![format!("query: {q}")],
            &|| !cancel.load(Ordering::Acquire),
            deadline,
        )?
        .pop()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::retrieval::{chunks, Document};

    #[test]
    #[ignore = "Requires MC_E5_DIR and MC_E5_PYTHON pointing to a local ONNX model and runtime"]
    fn offline_embedding_protocol() {
        let worker = Model::open(&Config::default()).expect("Missing local inference files");
        let mut docs = Documents::new();
        docs.insert(
            "sample.txt".into(),
            Document {
                hash: [0; 32],
                chunks: chunks("会议 test"),
            },
        );
        assert!(worker.index(&mut docs, None, &|| true, |_, _| {}));
        let passage = &docs["sample.txt"].chunks[0].vector;
        let query = worker
            .query(
                "会议",
                &AtomicBool::new(false),
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap();
        for vector in [passage, &query] {
            assert_eq!(vector.len(), SIZE);
            assert!((vector.iter().map(|n| n * n).sum::<f32>() - 1.).abs() < 0.001);
        }
    }
}
