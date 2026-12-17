//! Local ranking and reference packing. Both rankers filter scope before top-k.
use super::prompts::{clip, units, RAG_BUDGET};
use crate::data::SourceRef;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{
        atomic::{AtomicBool, Ordering},
        LazyLock,
    },
    time::Instant,
};
use unicode_normalization::UnicodeNormalization;

#[derive(Serialize, Deserialize)]
pub(super) struct Chunk {
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vector: Vec<f32>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Document {
    pub hash: [u8; 32],
    pub chunks: Vec<Chunk>,
}
pub(super) type Documents = BTreeMap<String, Document>;

pub(super) fn chunks(mut text: &str) -> Vec<Chunk> {
    // Keep paragraphs together where possible, then prefer sentence breaks.
    let mut out = Vec::new();
    text = text.trim();
    let mut overlap = "";
    while !text.is_empty() {
        let mut part = clip(text, 650);
        if part.len() < text.len() {
            let room = |i: &usize| *i > part.len() / 2;
            if let Some(pos) = part.rfind("\n\n").filter(room).or_else(|| {
                part.rfind(['。', '！', '？', '；', '!', '?', '.', ';'])
                    .filter(room)
                    .map(|i| i + part[i..].chars().next().unwrap().len_utf8())
            }) {
                part = &part[..pos];
            }
        }
        let chunk = if overlap.is_empty() {
            part.trim().to_owned()
        } else {
            format!("{overlap}\n\n{}", part.trim())
        };
        out.push(Chunk {
            text: chunk,
            vector: Vec::new(),
        });
        let mut start = part.len();
        let mut room = 80;
        for (pos, ch) in part.char_indices().rev() {
            if room < ch.len_utf16() {
                break;
            }
            room -= ch.len_utf16();
            start = pos;
        }
        let tail = &part[start..];
        overlap = tail
            .split_once([' ', '\n', '。', '！', '？', '；', '!', '?', '.', ';'])
            .map_or(tail, |(_, s)| s)
            .trim();
        text = text[part.len()..].trim_start();
    }
    out
}

fn terms(text: &str) -> HashMap<String, usize> {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"[a-z0-9][a-z0-9_.+#/-]*|[\p{Han}\p{Hiragana}\p{Katakana}]+").unwrap()
    });
    let normalized = text.nfkc().collect::<String>().to_lowercase();
    let mut out = HashMap::new();
    for m in WORDS.find_iter(&normalized) {
        let run = m.as_str();
        if run.is_ascii() || run.chars().nth(1).is_none() {
            *out.entry(run.to_owned()).or_default() += 1;
        } else {
            for (a, b) in run.chars().zip(run.chars().skip(1)) {
                *out.entry(String::from_iter([a, b])).or_default() += 1;
            }
        }
    }
    out
}

fn normalized(path: &str) -> String {
    path.replace('\\', "/")
        .trim_start_matches("./")
        .trim_end_matches('/')
        .to_lowercase()
}

struct Row {
    ordinal: usize,
    path: String,
    normalized: String,
    text: String,
    vector: Vec<f32>,
}

#[derive(Default)]
pub(super) struct Corpus {
    rows: Vec<Row>,
    postings: HashMap<String, Vec<(usize, usize)>>,
}

impl Corpus {
    pub fn from_docs(docs: Documents) -> Self {
        let mut index = Self::default();
        for (path, doc) in docs {
            let norm = normalized(&path);
            for (ordinal, chunk) in doc.chunks.into_iter().enumerate() {
                let id = index.rows.len();
                for (term, count) in terms(&format!("{path} {}", chunk.text)) {
                    index.postings.entry(term).or_default().push((id, count));
                }
                index.rows.push(Row {
                    ordinal,
                    path: path.clone(),
                    normalized: norm.clone(),
                    text: chunk.text,
                    vector: chunk.vector,
                });
            }
        }
        index
    }

    pub fn search(
        &self,
        q: &str,
        paths: &[String],
        vector: Option<&[f32]>,
        cancel: &AtomicBool,
        deadline: Instant,
    ) -> (String, Vec<SourceRef>) {
        let scope: HashSet<_> = paths.iter().map(|v| normalized(v)).collect();
        let allowed = |row: &Row| {
            scope.is_empty()
                || scope.contains(&row.normalized)
                || row
                    .normalized
                    .match_indices('/')
                    .any(|(i, _)| scope.contains(&row.normalized[..i]))
        };
        let stopped = || cancel.load(Ordering::Acquire) || Instant::now() > deadline;
        let mut lexical = HashMap::new();
        for (term, count) in terms(q) {
            if stopped() {
                return Default::default();
            }
            let weight = if units(&term) > 2 { 2 } else { 1 };
            if let Some(list) = self.postings.get(&term) {
                for (i, &(id, n)) in list.iter().enumerate() {
                    if i % 128 == 0 && stopped() {
                        return Default::default();
                    }
                    if allowed(&self.rows[id]) {
                        *lexical.entry(id).or_insert(0.0) += (weight * count.min(n)) as f32;
                    }
                }
            }
        }
        let mut fused = HashMap::new();
        add_ranks(&mut fused, lexical.into_iter().collect());
        if let Some(v) = vector {
            let mut dense = Vec::new();
            for (id, row) in self.rows.iter().enumerate() {
                if id % 128 == 0 && stopped() {
                    break;
                }
                if !allowed(row) || v.is_empty() || row.vector.len() != v.len() {
                    continue;
                }
                let score = v.iter().zip(&row.vector).map(|(a, b)| a * b).sum::<f32>();
                if score.is_finite() {
                    dense.push((id, score));
                }
            }
            if !stopped() {
                add_ranks(&mut fused, dense);
            }
        }
        if cancel.load(Ordering::Acquire) {
            return Default::default();
        }
        let mut selected: Vec<_> = fused.into_iter().collect();
        sort(&mut selected);
        self.pack(&selected)
    }

    fn pack(&self, ranked: &[(usize, f32)]) -> (String, Vec<SourceRef>) {
        let mut refs = Vec::new();
        let mut seen: Vec<HashSet<String>> = Vec::new();
        let mut paths = HashMap::new();
        let mut context = String::new();
        let mut room = RAG_BUDGET;
        for &(id, score) in ranked {
            let row = &self.rows[id];
            let count = paths.entry(&row.path).or_insert(0);
            if *count >= 2 {
                continue;
            }
            let words: HashSet<_> = terms(&row.text).into_keys().collect();
            if seen.iter().any(|other| {
                let common = words.intersection(other).count();
                common > 0 && common * 100 >= 85 * (words.len() + other.len() - common)
            }) {
                continue;
            }
            let sep = if context.is_empty() { "" } else { "\n\n" };
            let header = format!("{sep}【来源：{}】\n", row.path);
            if units(&header) >= room {
                continue;
            }
            let body = clip(&row.text, room - units(&header));
            if body.is_empty() {
                break;
            }
            context.push_str(&header);
            context.push_str(body);
            room -= units(&header) + units(body);
            let digest = |s: &str, n: usize| {
                super::library::sha256(s.as_bytes()).unwrap_or_default()[..n]
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            };
            let document_id = digest(&row.path, 16);
            refs.push(SourceRef {
                chunk_id: format!("{document_id}:{}:{}", row.ordinal, digest(&row.text, 6)),
                document_id,
                path: row.path.clone(),
                name: row.path.rsplit('/').next().unwrap_or_default().into(),
                score: f64::from(score),
                excerpt: clip(body, 240).into(),
            });
            *count += 1;
            seen.push(words);
            if seen.len() == 6 || body.len() != row.text.len() {
                break;
            }
        }
        (context, refs)
    }
}

fn sort(items: &mut [(usize, f32)]) {
    items.sort_unstable_by(|(i, a), (j, b)| b.total_cmp(a).then(i.cmp(j)));
}

fn add_ranks(fused: &mut HashMap<usize, f32>, mut items: Vec<(usize, f32)>) {
    sort(&mut items);
    for (rank, (id, _)) in items.into_iter().take(24).enumerate() {
        *fused.entry(id).or_default() += 1. / (61 + rank) as f32;
    }
}
