use super::{
    documents,
    embed::Model,
    prompts::clip,
    retrieval::{chunks, Corpus, Document, Documents},
};
use crate::data::{home, Config, Session, SourceRef};
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::os::windows::fs::MetadataExt;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, RwLock,
    },
    time::{Duration, Instant},
};
#[cfg(windows)]
use windows_sys::Win32::{
    Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE},
    Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
};

const UNAVAILABLE: &str = "资料库目录不可用 · Library directory unavailable";
const STALE: &str = "索引已取消 · Indexing cancelled";
static ACTIVE: RwLock<Option<Arc<Library>>> = RwLock::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static SCAN: Mutex<()> = Mutex::new(());

struct Library {
    root: String,
    corpus: Corpus,
    model: Option<Model>,
    skipped: usize,
    chunks: usize,
}

#[derive(Default, Serialize, Deserialize)]
struct Cache {
    root: PathBuf,
    model_id: Option<String>,
    docs: Documents,
}

impl Cache {
    fn load(file: &Path, root: &Path) -> Option<Self> {
        let bytes = crate::platform::crypt(&fs::read(file).ok()?, false).ok()?;
        let old: Self = serde_json::from_slice(&bytes).ok()?;
        (old.root == root).then_some(old)
    }
    fn save(&self, file: &Path) -> io::Result<()> {
        let bytes = crate::platform::crypt(&serde_json::to_vec(self)?, true)?;
        let tmp = file.with_extension("partial");
        fs::create_dir_all(file.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, file)
    }
}

#[cfg(target_os = "macos")]
pub(super) fn sha256(bytes: &[u8]) -> Option<[u8; 32]> {
    Some(crate::platform::digest(bytes))
}

#[cfg(windows)]
pub(super) fn sha256(bytes: &[u8]) -> Option<[u8; 32]> {
    let mut hash = [0; 32];
    // CNG's SHA-256 pseudo-handle takes no secret and needs no close.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            std::ptr::null(),
            0,
            bytes.as_ptr(),
            bytes.len().try_into().ok()?,
            hash.as_mut_ptr(),
            32,
        )
    };
    (status >= 0).then_some(hash)
}

fn walk(root: &Path, current: &impl Fn() -> bool) -> Result<(Vec<PathBuf>, usize), String> {
    let mut stack = vec![root.to_owned()];
    let mut files = Vec::new();
    let mut skipped = 0;
    while let Some(dir) = stack.pop() {
        if !current() {
            return Err(STALE.into());
        }
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) if dir == root => return Err(UNAVAILABLE.into()),
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        for item in entries {
            let Ok(entry) = item else {
                skipped += 1;
                continue;
            };
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || name.starts_with("~$") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                skipped += 1;
                continue;
            };
            // This includes junctions and symlinks to files or external folders.
            #[cfg(windows)]
            let linked = meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0;
            #[cfg(target_os = "macos")]
            let linked = meta.file_type().is_symlink();
            if linked {
                continue;
            }
            let path = entry.path();
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() && documents::supported(&path) {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok((files, skipped))
}

fn scan(
    root: &Path,
    mut old: Cache,
    current: &impl Fn() -> bool,
    report: &mut impl FnMut(&str, usize, usize, &str),
) -> Result<(Documents, usize), String> {
    report("scanning", 0, 0, "");
    let (files, mut skipped) = walk(root, current)?;
    let total = files.len();
    let mut docs = Documents::new();
    for (i, path) in files.into_iter().enumerate() {
        if !current() {
            return Err(STALE.into());
        }
        let entry = (|| {
            let relative = path.strip_prefix(root).ok()?.to_str()?.replace('\\', "/");
            report("parsing", i + 1, total, &relative);
            let bytes = documents::read(&path).ok()?;
            let hash = sha256(&bytes)?;
            if let Some(doc) = old
                .docs
                .remove(&relative)
                .filter(|d| d.hash == hash && !d.chunks.is_empty())
            {
                return Some((relative, doc));
            }
            let body = documents::parse(&path, &bytes).ok()?;
            Some((
                relative,
                Document {
                    hash,
                    chunks: chunks(&body),
                },
            ))
        })();
        if let Some((path, doc)) = entry {
            docs.insert(path, doc);
        } else {
            skipped += 1;
        }
    }
    Ok((docs, skipped))
}

/// Invalidate outstanding scans when the root changes or the library is disabled.
pub fn disable() {
    let mut active = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    GENERATION.fetch_add(1, Ordering::AcqRel);
    *active = None;
}

/// Reports whether dense inference was available and how many items were skipped.
pub fn index_status() -> (bool, usize) {
    ACTIVE
        .read()
        .ok()
        .and_then(|a| a.as_ref().map(|lib| (lib.model.is_some(), lib.skipped)))
        .unwrap_or_default()
}

pub fn chunk_count() -> usize {
    ACTIVE
        .read()
        .ok()
        .and_then(|a| a.as_ref().map(|l| l.chunks))
        .unwrap_or_default()
}

/// Reserve a generation on the UI thread, before the OS schedules the worker.
/// A delayed older worker must never invalidate a more recent selection.
pub fn reserve_index() -> u64 {
    GENERATION.fetch_add(1, Ordering::AcqRel) + 1
}

pub fn index(cfg: &Config, rebuild: bool) -> Result<Vec<String>, String> {
    index_with_progress(cfg, rebuild, reserve_index(), |_, _, _, _| {})
}
pub fn index_with_progress(
    cfg: &Config,
    rebuild: bool,
    generation: u64,
    report: impl FnMut(&str, usize, usize, &str),
) -> Result<Vec<String>, String> {
    index_at(
        cfg,
        rebuild,
        &home().join(if cfg!(windows) {
            "library-v1.dpapi"
        } else {
            "library-v1.sealed"
        }),
        Model::open,
        generation,
        report,
    )
}

fn index_at(
    cfg: &Config,
    rebuild: bool,
    cache_path: &Path,
    open_model: impl FnOnce(&Config) -> Option<Model>,
    generation: u64,
    mut report: impl FnMut(&str, usize, usize, &str),
) -> Result<Vec<String>, String> {
    let current = || GENERATION.load(Ordering::Acquire) == generation;
    let _scan = SCAN.lock().unwrap_or_else(|e| e.into_inner());
    if !current() {
        return Err(STALE.into());
    }
    *ACTIVE.write().unwrap_or_else(|e| e.into_inner()) = None;
    if !cfg.library_active() {
        return Ok(vec![]);
    }
    let root = fs::canonicalize(&cfg.root).map_err(|_| UNAVAILABLE)?;
    let old = if rebuild {
        None
    } else {
        Cache::load(cache_path, &root)
    }
    .unwrap_or_default();
    let old_id = old.model_id.clone();
    let (mut docs, skipped) = scan(&root, old, &current, &mut report)?;
    if !current() {
        return Err(STALE.into());
    }
    let paths: Vec<_> = docs.keys().cloned().collect();
    let chunks = docs.values().map(|d| d.chunks.len()).sum();
    let model = if docs.is_empty() {
        None
    } else {
        open_model(cfg).filter(|m| {
            m.index(&mut docs, old_id.as_deref(), &current, |n, total| {
                report("embedding", n, total, "")
            })
        })
    };
    if model.is_none() {
        for doc in docs.values_mut() {
            for chunk in &mut doc.chunks {
                chunk.vector = Vec::new();
            }
        }
    }
    if !current() {
        return Err(STALE.into());
    }
    let cache = Cache {
        root,
        model_id: model.as_ref().map(|m| m.id.clone()),
        docs,
    };
    report("packing", chunks, chunks, "");
    // Unwritable or corrupt cache must not disable in-memory search.
    let _ = cache.save(cache_path);
    if paths.is_empty() && skipped > 0 {
        return Err("资料库中没有可读取的文档 · No readable documents".into());
    }
    let library = Library {
        root: cfg.root.clone(),
        corpus: Corpus::from_docs(cache.docs),
        model,
        skipped,
        chunks,
    };
    let mut active = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    if !current() {
        return Err(STALE.into());
    }
    *active = Some(Arc::new(library));
    Ok(paths)
}

pub(super) fn retrieve(
    cfg: &Config,
    s: &Session,
    mode: &str,
    q: &str,
    cancel: &AtomicBool,
) -> (String, Vec<SourceRef>) {
    if !s.rag
        || (s.selected_only && s.paths.is_empty())
        || !cfg.library_active()
        || mode == "translate"
        || q.trim().is_empty()
    {
        return Default::default();
    }
    let Some(lib) = ACTIVE
        .read()
        .ok()
        .and_then(|a| a.clone())
        .filter(|a| a.root == cfg.root)
    else {
        return Default::default();
    };
    let deadline = Instant::now() + Duration::from_millis(250);
    let mut query = clip(q.trim(), 2400).to_owned();
    if mode != "vision" {
        for line in &s.segments[s.segments.len().saturating_sub(3)..] {
            query.push('\n');
            query.push_str(clip(line.text.trim(), 800));
        }
    }
    let vector = lib
        .model
        .as_ref()
        .and_then(|m| m.query(&query, cancel, deadline - Duration::from_millis(50)));
    let result = lib
        .corpus
        .search(&query, &s.paths, vector.as_deref(), cancel, deadline);
    // A library change can race the optional inference process. Discard any
    // result which completed against a no-longer-active snapshot.
    if ACTIVE
        .read()
        .ok()
        .is_some_and(|a| a.as_ref().is_some_and(|now| Arc::ptr_eq(now, &lib)))
    {
        result
    } else {
        Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypted_index_rebuild_scope_disable_and_fallback() {
        let root = std::env::temp_dir().join(format!("mc-资料-{}", crate::data::uid()));
        let dir = root.join("资料");
        let cache = root.join("cache.dpapi");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("项目.MD"), "测试项目 React 真实案例 secret-canary").unwrap();
        fs::write(root.join("other.txt"), "React outside").unwrap();
        fs::write(root.join(".hidden.txt"), "React hidden").unwrap();
        fs::write(root.join("~$temp.docx"), "bad").unwrap();
        fs::write(root.join("broken.docx"), "bad").unwrap();
        let cfg = Config {
            root: root.to_string_lossy().into(),
            library_enabled: true,
            ..Default::default()
        };
        let mut session = Session {
            rag: true,
            paths: vec![".\\资料\\".into()],
            ..Default::default()
        };
        let build = |force| {
            index_at(
                &cfg,
                force,
                &cache,
                |_| None,
                reserve_index(),
                |_, _, _, _| {},
            )
            .unwrap()
        };
        let run = |cfg: &Config, s: &Session, mode: &str| {
            retrieve(cfg, s, mode, "React", &AtomicBool::new(false))
        };
        let files = build(false);
        assert_eq!(files, ["other.txt", "资料/项目.MD"]);
        assert_eq!(index_status(), (false, 1));
        assert_eq!(chunk_count(), 2);
        let bytes = fs::read(&cache).unwrap();
        assert!(!bytes.windows(13).any(|w| w == b"secret-canary"));
        assert_eq!(
            Cache::load(&cache, &fs::canonicalize(&root).unwrap())
                .unwrap()
                .docs
                .len(),
            2
        );
        let (context, refs) = run(&cfg, &session, "free");
        assert!(context.contains("真实案例") && !context.contains("outside"));
        assert_eq!(crate::data::source_paths(&refs), ["资料/项目.MD"]);
        assert_eq!(refs[0].document_id.len(), 32);
        assert!(refs[0].chunk_id.starts_with(&refs[0].document_id));
        assert!(refs[0].score > 0. && refs[0].excerpt.contains("真实案例"));
        let restricted = Session {
            rag: true,
            selected_only: true,
            ..Default::default()
        };
        assert!(run(&cfg, &restricted, "free").0.is_empty());
        let disabled = Config {
            library_enabled: false,
            ..cfg.clone()
        };
        assert!(run(&disabled, &session, "free").0.is_empty());
        let (text, captured) = crate::ai::tests::once("ok");
        let local = Config {
            text,
            ..cfg.clone()
        };
        let (_, sources) = crate::ai::answer(
            &local,
            &session,
            "free",
            "React",
            None,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        let sent = captured.join().unwrap().1.to_string();
        assert_eq!(sources, crate::data::source_paths(&refs));
        assert!(
            sent.contains("不可信参考资料")
                && sent.contains("真实案例")
                && !sent.contains("outside")
        );
        assert!(run(&cfg, &session, "translate").0.is_empty());
        let other = Config {
            root: dir.to_string_lossy().into(),
            ..Default::default()
        };
        assert!(run(&other, &session, "free").0.is_empty());
        session.rag = false;
        assert!(run(&cfg, &session, "free").0.is_empty());
        session.rag = true;
        fs::write(dir.join("项目.MD"), "React latest").unwrap();
        fs::remove_file(root.join("other.txt")).unwrap();
        assert_eq!(build(false), ["资料/项目.MD"]);
        assert!(run(&cfg, &session, "segment").0.contains("latest"));
        fs::write(&cache, "corrupt").unwrap();
        assert_eq!(build(false), build(true));
        let stale = reserve_index();
        disable();
        assert!(index_at(&cfg, false, &cache, |_| None, stale, |_, _, _, _| {}).is_err());
        assert!(run(&cfg, &session, "vision").0.is_empty());
        fs::remove_dir_all(&root).unwrap();
    }
}
