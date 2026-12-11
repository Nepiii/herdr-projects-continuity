//! Which events of other machines this machine told, kept in the data folder (`notify-told.json`), so that an event
//! claimed again after a lost answer is told once only (far.rs). Kept a day.
use crate::clock::now;
use crate::json::*;
use crate::store::files::{data_dir, read_obj, with_lock, write_json};

const KEEP: i64 = 24 * 3_600_000;
fn file() -> std::path::PathBuf { data_dir().join("notify-told.json") }
/// Is this the first time `me` tells this event of `label`'s task `e` (id, event, stage, at)? It is noted as told.
pub fn first(me: &str, label: &str, e: &Value) -> bool {
    let key = format!("{me} {label}:{} {} {} {}", e.s("id"), e.s("event"), e.s("stage"), e.i("at"));
    let at = now();
    with_lock("notify-told", || {
        let mut all = read_obj(&file()).unwrap_or_default();
        if all.has(&key) { return Ok(false); }
        all.retain(|_, v| at - v.as_i64().unwrap_or(0) < KEEP);
        all.put(&key, at);
        write_json(&file(), &Value::Object(all))?;
        Ok(true)
    }).unwrap_or(true)
}
