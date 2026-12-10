//! Persistent pending solicitation lines, published once to the machine's measures journal.
use crate::err::Res;
use crate::json::*;
use crate::store::files::{data_dir, read_json, with_lock, with_task_lock, write_json};
use crate::store::tasks::{self, ListOpts, Task};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

pub(in crate::store) const PENDING: &str = "pendingRequestMeasures";

/// This goes into the same atomic task write as the state transition.
pub fn queue(t: &mut Task, line: Option<Value>) {
    let Some(line) = line else { return };
    let mut pending = t.arr(PENDING).to_vec();
    pending.push(line);
    t.put(PENDING, pending);
}

/// The task lock remains held until it acknowledges the journal write. A failed acknowledgement can be retried.
pub fn flush_task(t: &mut Task, fresh: bool) {
    let pending = t.arr(PENDING);
    if pending.is_empty() || publish(pending, fresh).is_err() { return; }
    let pending = t.shift_remove(PENDING).unwrap();
    if tasks::save(t).is_err() { t.put(PENDING, pending); }
}

fn cleared_dir() -> PathBuf { data_dir().join("cleared-request-measures") }
fn cleared_file(id: &str) -> PathBuf { cleared_dir().join(id) }

/// Keep the lines before the task record can be deleted. A file prepared for a task that still exists is ignored.
pub fn prepare_clear(t: &Task) -> Res<()> {
    let mut pending = t.arr(PENDING).to_vec();
    pending.extend(super::requests::cleared(t));
    let file = cleared_file(t.s("id"));
    if !pending.is_empty() { write_json(&file, &json!(pending))?; }
    else if file.exists() { fs::remove_file(file)?; }
    Ok(())
}

pub fn flush_cleared(id: &str) {
    let file = cleared_file(id);
    if let Some(Value::Array(pending)) = read_json(&file) {
        if publish(&pending, false).is_ok() { let _ = fs::remove_file(file); }
    }
}

/// Called by the keeper even if no task changes. Archived tasks can have a pending line too.
pub fn retry() {
    for t in tasks::shared(ListOpts { include_archived: true, ..Default::default() }).iter().filter(|t| t.b(PENDING)) {
        let id = t.s("id");
        let _ = with_task_lock(id, 0, || {
            if let Some(mut t) = tasks::get(id) { flush_task(&mut t, false); }
            Ok(())
        });
    }
    for repo in tasks::read_dir_names(&cleared_dir()) {
        for task in tasks::read_dir_names(&cleared_dir().join(&repo)) {
            if !task.bytes().all(|b| b.is_ascii_digit()) { continue; }
            let id = format!("{repo}/{task}");
            let _ = with_task_lock(&id, 0, || {
                if tasks::get(&id).is_none() { flush_cleared(&id); }
                Ok(())
            });
        }
    }
}

fn key(line: &Value) -> (String, String) { (line.t("request_id"), line.t("event")) }

fn publish(pending: &[Value], fresh: bool) -> Res<()> {
    with_lock("measures", || {
        let mut log = open_log()?;
        // The immediate append has a new identity. On recovery, an earlier append may have survived its acknowledgement.
        if fresh {
            for line in pending { append_to(&mut log, line)?; }
        } else {
            let mut wanted: HashSet<_> = pending.iter().map(key).collect();
            log.seek(SeekFrom::Start(0))?;
            for line in BufReader::new(&mut log).lines() {
                if let Ok(event) = serde_json::from_str::<Value>(&line?) { wanted.remove(&key(&event)); }
                if wanted.is_empty() { break; }
            }
            for line in pending { if wanted.remove(&key(line)) { append_to(&mut log, line)?; } }
        }
        log.sync_data()?;
        Ok(())
    })
}

/// Other measures use the same lock so a partial write cannot run into a different event.
pub(super) fn append(line: &Value) -> Res<()> {
    with_lock("measures", || append_to(&mut open_log()?, line))
}

fn open_log() -> Res<File> {
    let mut log = OpenOptions::new().read(true).append(true).create(true).open(super::file())?;
    let mut end = log.seek(SeekFrom::End(0))?;
    if end == 0 { return Ok(log); }
    log.seek(SeekFrom::End(-1))?;
    let mut last = [0u8; 1];
    log.read_exact(&mut last)?;
    if last[0] == b'\n' { return Ok(log); }
    // An interrupted append may have left an incomplete line. Its solicitation is still pending.
    let mut chunk = [0u8; 4096];
    while end > 0 {
        let start = end.saturating_sub(chunk.len() as u64);
        let bytes = &mut chunk[..(end - start) as usize];
        log.seek(SeekFrom::Start(start))?;
        log.read_exact(bytes)?;
        if let Some(last) = bytes.iter().rposition(|&b| b == b'\n') {
            log.set_len(start + last as u64 + 1)?;
            return Ok(log);
        }
        end = start;
    }
    log.set_len(0)?;
    Ok(log)
}

fn append_to(log: &mut File, line: &Value) -> Res<()> {
    let end = log.seek(SeekFrom::End(0))?;
    let bytes = format!("{}\n", serde_json::to_string(&tidy(line.clone()))?);
    if let Err(error) = log.write_all(bytes.as_bytes()) {
        let _ = log.set_len(end);
        return Err(error.into());
    }
    Ok(())
}
