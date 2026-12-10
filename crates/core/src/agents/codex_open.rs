//! Where a Codex conversation's newest turn stands, from its saved file: at work (with its id), interrupted, or ended.
use super::read_turn::TAIL;
use crate::json::*;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, PartialEq, Clone)]
pub enum Standing { Open(String), Interrupted, Ended }
/// The newest start or end of a turn, looked for from the file's end, further back until one is found: a turn may write
/// any amount after its start.
pub fn standing(file: &Path) -> Option<Standing> {
    let mut f = std::fs::File::open(file).ok()?;
    let size = f.metadata().ok()?.len();
    let mut bytes = TAIL;
    loop {
        let len = size.min(bytes);
        f.seek(SeekFrom::Start(size - len)).ok()?;
        let mut buf = vec![0u8; len as usize];
        f.read_exact(&mut buf).ok()?;
        let found = String::from_utf8_lossy(&buf).lines().rev().filter(|l| ["task_started", "task_complete", "turn_aborted"].iter().any(|w| l.contains(w))).find_map(of);
        if found.is_some() || len == size { return found; }
        bytes *= 4;
    }
}
fn of(line: &str) -> Option<Standing> {
    let e = serde_json::from_str::<Value>(line).ok().filter(|e| e.s("type") == "event_msg")?;
    match e.at("payload").s("type") {
        "task_started" => Some(Standing::Open(e.at("payload").t("turn_id"))),
        "task_complete" => Some(Standing::Ended),
        "turn_aborted" => Some(Standing::Interrupted),
        _ => None,
    }
}
