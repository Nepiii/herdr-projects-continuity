//! What the review of automatic choices reads of a task's report folder: the text of its reports, and the files that are
//! not text by name, path and hash. A file that is not text never stops a task; a report that cannot be read does.
use crate::err::{Error, Res};
use crate::json::*;
use crate::research::{report_sources, FIRST};
use sha1_smol::Sha1;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Endings of a document written to be read. Another text file (data, a script) is the report only when there is none.
const DOCUMENTS: [&str; 5] = ["md", "markdown", "txt", "html", "htm"];

pub struct ReportFiles { pub reports: Vec<Value>, pub others: Vec<Value> }
enum Content { Text(String), Other(String) }

fn ending(name: &str) -> String { Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }

/// Text is UTF-8 without a NUL byte. An SVG and a PDF may be that too, but they are to be looked at, not read.
fn content_of(path: &Path, name: &str) -> io::Result<Content> {
    let mut file = File::open(path)?;
    let mut bytes = Vec::new();
    (&mut file).take(8192).read_to_end(&mut bytes)?;
    if ending(name) == "svg" || bytes.contains(&0) || bytes.starts_with(b"%PDF-") {
        // Hashed piece by piece: it may be a long recording.
        let mut sum = Sha1::from(&bytes);
        let mut piece = vec![0; 1 << 16];
        loop {
            match file.read(&mut piece) {
                Ok(0) => return Ok(Content::Other(sum.digest().to_string())),
                Ok(n) => sum.update(&piece[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }
    file.read_to_end(&mut bytes)?;
    Ok(match String::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => Content::Text(text),
        Ok(text) => Content::Other(Sha1::from(text).digest().to_string()),
        Err(e) => Content::Other(Sha1::from(e.as_bytes()).digest().to_string()),
    })
}

/// The files of a folder and of those in it (captures/, img/), nothing hidden and no link followed. A folder inside it
/// that cannot be listed stands in the list itself.
fn walk(dir: &Path, under: &str, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') { continue; }
        let (kind, name, path) = (entry.file_type()?, format!("{under}{name}"), entry.path());
        if kind.is_file() || (kind.is_dir() && walk(&path, &format!("{name}/"), out).is_err()) { out.push((name, path)); }
    }
    Ok(())
}

pub fn report_files(dir: &Path) -> Res<ReportFiles> {
    let mut files = Vec::new();
    match walk(dir, "", &mut files) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(unlisted(e)),
        _ => files.sort(),
    }
    let (mut named, mut rest, mut others) = (vec![], vec![], vec![]);
    for (name, path) in files {
        let rank = FIRST.iter().position(|n| *n == name);
        let document = DOCUMENTS.contains(&ending(&name).as_str());
        let top = !name.contains('/');
        match content_of(&path, &name) {
            Ok(Content::Other(sha1)) => others.push(json!({ "file": name, "path": path.display().to_string(), "sha1": sha1 })),
            Err(_) if !(top && document) => others.push(json!({ "file": name, "path": path.display().to_string(), "unreadable": true })),
            _ if !top => {}
            read => {
                let text = read.map(|c| match c { Content::Text(text) => text, Content::Other(_) => String::new() });
                match rank { Some(rank) => named.push((rank, name, text)), None => rest.push((!document, name, text)) }
            }
        }
    }
    named.sort_by_key(|(rank, ..)| *rank);
    rest.sort_by_key(|(other, ..)| *other); // by name already
    let chosen: Vec<_> = if named.is_empty() { rest.into_iter().take(1).map(|(_, name, text)| (name, text)).collect() } else { named.into_iter().map(|(_, name, text)| (name, text)).collect() };
    let reports = chosen.into_iter().map(|(name, text)| Ok(report(&name, text.map_err(|e| unread(&name, e))?))).collect::<Res<Vec<_>>>()?;
    Ok(ReportFiles { reports, others })
}

/// The reports as snapshots held them before they named the other files: the first file of the folder when none has a
/// report's name, whatever it is.
pub fn reports_before(dir: &Path) -> Res<Vec<Value>> {
    report_sources(dir).map_err(unlisted)?.into_iter()
        .map(|name| Ok(report(&name, fs::read_to_string(dir.join(&name)).map_err(|e| unread(&name, e))?))).collect()
}

fn report(name: &str, text: String) -> Value { json!({ "file": name, "text": text }) }
fn unlisted(e: io::Error) -> Error { Error::new(format!("Could not list report files for the automatic choice review: {e}")) }
fn unread(name: &str, e: io::Error) -> Error { Error::new(format!("Could not read {name} for the automatic choice review: {e}")) }
