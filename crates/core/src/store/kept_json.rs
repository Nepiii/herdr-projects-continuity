//! The board's own JSON files as the tick (`during`) read them: a file read again only when its inode, size or times
//! changed, which every write changes (ours rename a new file over it), also from one tick to the next. The tick reads
//! each coordinator's state, the settings and each task many times over: a dozen times a second for each coordinator,
//! and a task's file can be a hundred kilobytes. Outside `during` nothing is kept or used. A file changed in
//! the last two seconds is read each time, as two writes in one tick of the file system's clock can leave its times
//! as they were (task_cache.rs does the same for the look at every task).
use crate::json::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SETTLE: Duration = Duration::from_secs(2);
/// Files kept at once: past that, all are read again.
const MOST: usize = 1024;
#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp { ino: u64, size: u64, mtime: (i64, i64), ctime: (i64, i64) }
#[derive(Default)]
struct Kept { depth: u32, files: HashMap<PathBuf, (Stamp, Option<Value>)> }
thread_local! { static KEPT: RefCell<Kept> = RefCell::new(Kept::default()); }

/// Runs `f` with the board's JSON files read once each, while they do not change.
pub fn during<T>(f: impl FnOnce() -> T) -> T {
    KEPT.with(|k| k.borrow_mut().depth += 1);
    struct Out;
    impl Drop for Out { fn drop(&mut self) { KEPT.with(|k| k.borrow_mut().depth -= 1); } }
    let _out = Out;
    f()
}
fn stamp(m: &std::fs::Metadata) -> Stamp { Stamp { ino: m.ino(), size: m.size(), mtime: (m.mtime(), m.mtime_nsec()), ctime: (m.ctime(), m.ctime_nsec()) } }
fn settled(s: &Stamp) -> bool {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let at = |(sec, ns): (i64, i64)| Duration::new(sec.max(0) as u64, ns.clamp(0, 999_999_999) as u32);
    at(s.mtime).max(at(s.ctime)) + SETTLE < now
}
/// A JSON file as `read` reads it: kept from an earlier read inside `during` when it did not change since.
pub fn read(file: &Path, read: impl FnOnce() -> Option<Value>) -> Option<Value> {
    if KEPT.with(|k| k.borrow().depth == 0) { return read(); }
    let Ok(m) = std::fs::metadata(file) else { forget(file); return read() };
    let now = stamp(&m);
    if let Some(v) = KEPT.with(|k| k.borrow().files.get(file).filter(|(s, _)| *s == now && settled(s)).map(|(_, v)| v.clone())) { return v; }
    let v = read();
    KEPT.with(|k| { if let Ok(mut k) = k.try_borrow_mut() { if k.files.len() >= MOST { k.files.clear(); } k.files.insert(file.to_path_buf(), (now, v.clone())); } });
    v
}
/// A file written or removed here: read again at the next look.
pub fn forget(file: &Path) { KEPT.with(|k| { if let Ok(mut k) = k.try_borrow_mut() { k.files.remove(file); } }); }
