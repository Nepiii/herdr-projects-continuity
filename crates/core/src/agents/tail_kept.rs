//! The end of a saved conversation kept between two reads: a file is read again only when its size or date changed,
//! and then only what was added since. The keeper looks at every coordinator's and working agent's conversation once
//! a second; these files grow to tens of megabytes, and reading their last 768 KB each time was most of its work.
//! A turn read from an unchanged file is kept too (`turn`), so an unchanged file costs one look at its size and date.
use super::read_turn::Turn;
use std::cell::Cell;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

/// Ends longer than this are read each time and not kept (a whole conversation, read once in a while).
const MOST_BYTES: u64 = 1 << 20;
/// Files kept at once; past that the one used longest ago goes.
const MOST_FILES: usize = 48;
/// Bytes compared where the old end meets what was added: a file written anew in between is read again whole.
const SEAM: u64 = 256;

#[derive(Clone, Copy, PartialEq)]
struct Stamp { len: u64, modified: Option<SystemTime>, ino: u64 }
fn stamp_of(file: &Path) -> std::io::Result<Stamp> { let m = std::fs::metadata(file)?; Ok(Stamp { len: m.len(), modified: m.modified().ok(), ino: m.ino() }) }
struct Kept { stamp: Stamp, buf: Vec<u8>, used: u64 }
#[derive(Default)]
struct Store { clock: u64, ends: HashMap<(PathBuf, u64), Kept>, turns: HashMap<(String, PathBuf, u64), (Stamp, Option<Turn>)> }
static STORE: LazyLock<Mutex<Store>> = LazyLock::new(Default::default);

thread_local! { static READ: Cell<u64> = const { Cell::new(0) }; }
/// Bytes of conversations this thread read from disk so far: what a test measures.
pub fn bytes_read() -> u64 { READ.with(|r| r.get()) }
fn read_at(f: &mut std::fs::File, from: u64, len: u64) -> std::io::Result<Vec<u8>> {
    f.seek(SeekFrom::Start(from))?;
    let mut buf = vec![0u8; len as usize];
    f.read_exact(&mut buf)?;
    READ.with(|r| r.set(r.get() + len));
    Ok(buf)
}
/// The last `bytes` of a file (all of it when it is shorter), and whether that is less than the whole file.
pub fn tail(file: &Path, bytes: u64) -> std::io::Result<(Vec<u8>, bool)> {
    let now = stamp_of(file)?;
    let want = now.len.min(bytes);
    let cut = want < now.len;
    if bytes > MOST_BYTES { return Ok((read_at(&mut std::fs::File::open(file)?, now.len - want, want)?, cut)); }
    let key = (file.to_path_buf(), bytes);
    let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
    s.clock += 1;
    let clock = s.clock;
    if let Some(k) = s.ends.get_mut(&key) {
        if k.stamp == now { k.used = clock; return Ok((k.buf.clone(), cut)); }
        // Grown, the same file: only what was added is read, with a little of the old end to be sure it is still there.
        if k.stamp.ino == now.ino && now.len > k.stamp.len {
            let seam = SEAM.min(k.buf.len() as u64);
            let mut f = std::fs::File::open(file)?;
            let added = read_at(&mut f, k.stamp.len - seam, now.len - k.stamp.len + seam)?;
            if k.buf[k.buf.len() - seam as usize..] == added[..seam as usize] {
                k.buf.extend_from_slice(&added[seam as usize..]);
                let extra = k.buf.len() - want as usize;
                k.buf.drain(..extra);
                k.stamp = now;
                k.used = clock;
                return Ok((k.buf.clone(), cut));
            }
        }
    }
    let buf = read_at(&mut std::fs::File::open(file)?, now.len - want, want)?;
    if s.ends.len() >= MOST_FILES && !s.ends.contains_key(&key) {
        if let Some(old) = s.ends.iter().min_by_key(|(_, k)| k.used).map(|(k, _)| k.clone()) { s.ends.remove(&old); }
    }
    s.ends.insert(key, Kept { stamp: now, buf: buf.clone(), used: clock });
    Ok((buf, cut))
}
/// A program's last turn in a file, read again only when the file changed. `read`: the reader itself.
pub fn turn(kind: &str, file: &Path, bytes: u64, read: impl FnOnce() -> Option<Turn>) -> Option<Turn> {
    let Ok(now) = stamp_of(file) else { return read() };
    let key = (kind.to_string(), file.to_path_buf(), bytes);
    if let Some((st, t)) = STORE.lock().unwrap_or_else(|e| e.into_inner()).turns.get(&key) { if *st == now { return t.clone(); } }
    let t = read();
    let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
    if s.turns.len() >= MOST_FILES * 2 { s.turns.clear(); }
    s.turns.insert(key, (now, t.clone()));
    t
}
