//! The last list of tasks each other machine sent, kept in the data folder (`machines/<label>.json`): a board that
//! opens while a machine does not answer still shows that machine's tasks, as last seen. Written at most once a
//! minute for each machine while it answers (its list is asked far more often).
use crate::json::*;
use crate::store::files::{data_dir, read_obj, write_json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// How often a machine's list is written again while it answers.
const EVERY: i64 = 60000;
static WRITTEN: Mutex<Option<HashMap<PathBuf, i64>>> = Mutex::new(None);
fn file(label: &str) -> PathBuf { data_dir().join("machines").join(format!("{}.json", super::clean(label, "_.-"))) }
/// A machine answered with its list: kept, with when.
pub fn keep(label: &str, answer: &Value) {
    if label.is_empty() || !answer.at("tasks").is_array() { return; }
    let (f, now) = (file(label), crate::clock::now());
    {
        let mut w = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
        let w = w.get_or_insert_with(HashMap::new);
        if w.get(&f).is_some_and(|at| (now - at).abs() < EVERY) && f.exists() { return; }
        w.insert(f.clone(), now);
    }
    if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = write_json(&f, &json!({ "at": now, "answer": answer }));
}
/// The last list kept of a machine, and when it came.
pub fn last(label: &str) -> Option<(i64, Value)> {
    let o = read_obj(&file(label))?;
    o.at("answer").at("tasks").is_array().then(|| (o.i("at"), o.at("answer").clone()))
}
