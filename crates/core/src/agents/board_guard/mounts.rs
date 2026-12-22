//! The mounts a path is not looked up on: read-only ones of a distant or FUSE file system (rclone's Google Drive, NFS),
//! where each look may wait for the network. Which mount a path is on is read in the kernel's own list
//! (`/proc/self/mountinfo`), which asks nothing of the mounts themselves.
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

struct Mount { id: u64, parent: u64, at: PathBuf, far: bool }
#[derive(Default)]
pub struct Mounts(Vec<Mount>);
/// What is known of a path without a look at it: nothing (it is near, look), that it is a folder and no link (a far
/// mount's own folder, or one on the way to a mount inside it), or that it is on this far mount and may be anything.
pub enum Spot { Near, Folder, Far(usize) }

fn distant(kind: &str) -> bool { kind == "fuse" || kind.starts_with("fuse.") || matches!(kind, "nfs" | "nfs4" | "cifs" | "smb3" | "smbfs" | "9p" | "ceph" | "afs" | "lustre" | "beegfs" | "gpfs") }
/// A path as the list writes it: a space is `\040`.
fn path(s: &str) -> PathBuf {
    let (b, mut out, mut k) = (s.as_bytes(), vec![], 0);
    while k < b.len() {
        let code = (b[k] == b'\\').then(|| s.get(k + 1..k + 4).and_then(|o| u8::from_str_radix(o, 8).ok())).flatten();
        out.push(code.unwrap_or(b[k]));
        k += if code.is_some() { 4 } else { 1 };
    }
    OsString::from_vec(out).into()
}
impl Mounts {
    /// This machine's; none where there is no such list (a Mac): every path is looked up there.
    pub fn here() -> Mounts { Mounts::read(&String::from_utf8_lossy(&std::fs::read("/proc/self/mountinfo").unwrap_or_default())) }
    pub fn read(list: &str) -> Mounts {
        Mounts(list.lines().filter_map(|l| {
            let (own, fs) = l.split_once(" - ")?;
            let (own, fs): (Vec<&str>, Vec<&str>) = (own.split(' ').collect(), fs.split(' ').collect());
            let read_only = [own.get(5), fs.get(2)].into_iter().flatten().any(|o| o.split(',').any(|x| x == "ro"));
            Some(Mount { id: own.first()?.parse().ok()?, parent: own.get(1)?.parse().ok()?, at: path(own.get(4)?), far: read_only && distant(fs.first()?) })
        }).collect())
    }
    /// The mount a real path is on, followed from the top as the system does: one may cover another.
    fn over(&self, p: &Path) -> Option<usize> {
        let top = |m: &Mount| !self.0.iter().any(|o| o.id == m.parent && o.id != m.id);
        let mut cur: Option<usize> = None;
        for dir in p.ancestors().collect::<Vec<_>>().into_iter().rev() {
            for _ in 0..self.0.len() {
                let on = |m: &Mount| m.at == dir && match cur { Some(c) => m.parent == self.0[c].id && m.id != m.parent, None => top(m) };
                let Some(next) = self.0.iter().position(on) else { break };
                cur = Some(next);
            }
        }
        cur
    }
    /// The far mount this real path is on.
    pub fn far(&self, p: &Path) -> Option<usize> { if self.0.iter().any(|m| m.far) { self.over(p).filter(|k| self.0[*k].far) } else { None } }
    pub fn spot(&self, p: &Path) -> Spot {
        let Some(k) = self.far(p) else { return Spot::Near };
        let m = &self.0[k];
        if p == m.at || self.0.iter().any(|c| c.parent == m.id && c.at.starts_with(p)) { Spot::Folder } else { Spot::Far(k) }
    }
    /// Look this one up all the same.
    pub fn look_up(&mut self, k: usize) { self.0[k].far = false; }
    pub fn at(&self, k: usize) -> &Path { &self.0[k].at }
}
