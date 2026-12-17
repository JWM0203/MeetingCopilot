//! Offline document extraction. Neither Office nor any provider is invoked.
use encoding_rs::{Encoding, GB18030};
use std::{
    fs::File,
    io::{BufReader, Cursor, Read},
    path::Path,
};
use xml::reader::{EventReader, XmlEvent};

const LIMIT: u64 = 64 * 1024 * 1024;
const DOC_ERROR: &str = "文档格式无效或无法读取 · Cannot read document";
const TOO_LARGE: &str = "文档超过 64 MiB 限制 · Document over 64 MiB";

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub(super) fn supported(path: &Path) -> bool {
    matches!(
        extension(path).as_str(),
        "docx" | "pdf" | "txt" | "md" | "markdown"
    )
}

pub(super) fn read(path: &Path) -> Result<Vec<u8>, String> {
    let file = File::open(path).map_err(|_| DOC_ERROR)?;
    if file.metadata().map_err(|_| DOC_ERROR)?.len() > LIMIT {
        return Err(TOO_LARGE.into());
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| DOC_ERROR)?;
    if bytes.len() as u64 > LIMIT {
        return Err(TOO_LARGE.into());
    }
    Ok(bytes)
}

fn docx(bytes: &[u8]) -> Result<String, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| DOC_ERROR)?;
    let main = archive
        .by_name("word/document.xml")
        .map_err(|_| DOC_ERROR)?;
    if main.size() > LIMIT {
        return Err(TOO_LARGE.into());
    }
    let reader = EventReader::new(BufReader::new(main.take(LIMIT + 1)));
    let mut text = String::new();
    let mut writing = false;
    for event in reader {
        match event.map_err(|_| DOC_ERROR)? {
            XmlEvent::StartElement { name, .. } => match name.local_name.as_str() {
                "t" => writing = true,
                "br" | "cr" => text.push('\n'),
                "tab" => text.push('\t'),
                _ => {}
            },
            XmlEvent::Characters(s) | XmlEvent::Whitespace(s) | XmlEvent::CData(s) if writing => {
                text.push_str(&s)
            }
            XmlEvent::EndElement { name } => match name.local_name.as_str() {
                "t" => writing = false,
                "p" => text.push_str("\n\n"),
                _ => {}
            },
            _ => {}
        }
        if text.len() as u64 > LIMIT {
            return Err(TOO_LARGE.into());
        }
    }
    Ok(text)
}

fn plain(bytes: &[u8]) -> Result<String, String> {
    let encoding = if let Some((encoding, _)) = Encoding::for_bom(bytes) {
        encoding
    } else if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok(text.to_owned());
    } else {
        GB18030
    };
    let (text, _, bad) = encoding.decode(bytes);
    if bad {
        Err(DOC_ERROR.into())
    } else {
        Ok(text.into_owned())
    }
}

// Some plain-text PDF generators omit the cross-reference table. Only repair
// unambiguous, sequential objects and keep the original trailer and catalog.
fn recover_xref(bytes: &[u8]) -> Option<String> {
    let pdf = std::str::from_utf8(bytes).ok()?.trim_end();
    if !pdf.starts_with("%PDF-") || pdf.contains("startxref") || pdf.contains("/Encrypt") {
        return None;
    }
    let (body, trailer) = pdf.strip_suffix("%%EOF")?.rsplit_once("\ntrailer")?;
    // Recount plain, unfiltered streams before recording their byte offsets.
    // Keep more complex dictionaries (compression or indirect lengths) intact.
    let streams =
        regex::Regex::new(r"(?ms)^<<\s*/Length\s+[0-9]+\s*>>\r?\nstream\r?\n(.*?)\r?\nendstream\b")
            .ok()?;
    let body = streams.replace_all(body, |stream: &regex::Captures<'_>| {
        let data = &stream[1];
        format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len())
    });
    let mut offsets = Vec::new();
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        if let Some(id) = line.trim_end().strip_suffix(" 0 obj") {
            if id.parse::<usize>().ok()? != offsets.len() + 1 || offsets.len() >= 100_000 {
                return None;
            }
            offsets.push(offset);
        }
        offset += line.len();
    }
    if offsets.is_empty() || !trailer.contains("/Root") {
        return None;
    }
    let mut patched = format!(
        "{body}\nxref\n0 {}\n0000000000 65535 f \n",
        offsets.len() + 1
    );
    for offset in offsets {
        patched.push_str(&format!("{offset:010} 00000 n \n"));
    }
    patched.push_str(&format!(
        "trailer{trailer}\nstartxref\n{}\n%%EOF\n",
        body.len() + 1
    ));
    Some(patched)
}

fn pdf(bytes: &[u8]) -> Result<String, String> {
    let extract = |input: &[u8]| {
        std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(input))
            .ok()?
            .ok()
    };
    extract(bytes)
        .or_else(|| extract(recover_xref(bytes)?.as_bytes()))
        .ok_or_else(|| DOC_ERROR.into())
}

pub(super) fn parse(path: &Path, bytes: &[u8]) -> Result<String, String> {
    let text = match extension(path).as_str() {
        "md" | "txt" | "markdown" => plain(bytes)?,
        "docx" => docx(bytes)?,
        "pdf" => pdf(bytes)?,
        _ => return Err("不支持此文档类型 · Unsupported document format".into()),
    };
    if text.len() as u64 > LIMIT {
        return Err(TOO_LARGE.into());
    }
    let mut normalized = String::new();
    for line in text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .split('\n')
    {
        let line = line.trim_end();
        if line.is_empty() && normalized.ends_with("\n\n") {
            continue;
        }
        normalized.push_str(line);
        normalized.push('\n');
    }
    normalized.pop();
    if normalized.is_empty() || normalized.contains('\0') {
        return Err("未找到可读取的文字 · No readable text".into());
    }
    Ok(normalized)
}

pub fn import(path: &Path) -> Result<String, String> {
    parse(path, &read(path)?)
}
