//! Where a path really is: `.`, `..` and symbolic links followed as the system follows them, for a file that need not
//! be there yet; and the files a pattern (`*`, `?`, `[a-z]`) names. Nothing on a far mount (mounts.rs) is looked at: a
//! path that goes through one may lead anywhere, and says so. Each name on the way is looked up once per call.
use super::mounts::{Mounts, Spot};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

/// The looks at the disk.
pub trait Disk {
    /// Where a symbolic link points; None for anything else.
    fn link(&self, p: &Path) -> Option<PathBuf>;
    fn folder(&self, p: &Path) -> bool;
    fn names(&self, p: &Path) -> Option<Vec<String>>;
}
pub struct System;
impl Disk for System {
    fn link(&self, p: &Path) -> Option<PathBuf> { std::fs::read_link(p).ok() }
    fn folder(&self, p: &Path) -> bool { p.is_dir() }
    fn names(&self, p: &Path) -> Option<Vec<String>> { Some(std::fs::read_dir(p).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()) }
}
/// More links than the system follows in one path, for all a line's `cd` add up to.
const MOST_LINKS: u32 = 400;
/// What a name in a real folder is: a link, a link to somewhere on this far mount, or the path itself.
#[derive(Clone)]
enum Name { Link(PathBuf), Far(usize), Real(PathBuf) }
/// A real path: what exists of it as the system names it, the rest as it is written. `through`: the far mount it went
/// through, whose links are not known; it may then be anywhere.
pub struct Real { pub path: PathBuf, pub through: Option<usize> }
/// Links a line makes to what is on a far mount: the folder, the name (or pattern) in it, the mount.
type Made = (PathBuf, Vec<char>, usize);
pub struct Places { pub mounts: Mounts, disk: Box<dyn Disk>, seen: RefCell<HashMap<PathBuf, Name>>, made: RefCell<Vec<Made>> }

/// The real path of an absolute path, looked up wherever it is.
pub fn real(p: &Path) -> PathBuf { Places::new(Mounts::default(), Box::new(System)).real(p).path }
impl Places {
    pub fn new(mounts: Mounts, disk: Box<dyn Disk>) -> Places { Places { mounts, disk, seen: Default::default(), made: Default::default() } }
    /// The next call finds the disk as it is then.
    pub fn forget(&self) { self.seen.borrow_mut().clear(); self.made.borrow_mut().clear(); }
    pub fn real(&self, p: &Path) -> Real {
        let mut r = Real { path: "/".into(), through: None };
        self.walk(p, &mut r, &mut 0);
        r
    }
    fn walk(&self, p: &Path, r: &mut Real, links: &mut u32) {
        for c in p.components() {
            match c {
                Component::RootDir => r.path = "/".into(),
                Component::ParentDir => { r.path.pop(); }
                Component::Normal(n) => {
                    r.path.push(n);
                    match self.mounts.spot(&r.path) { Spot::Near => {} Spot::Folder => continue, Spot::Far(k) => { r.through = r.through.or(Some(k)); continue; } }
                    match self.name(&r.path) {
                        Name::Link(to) if *links < MOST_LINKS => { *links += 1; r.path.pop(); self.walk(&to, r, links); }
                        Name::Link(_) => {}
                        Name::Far(k) => r.through = r.through.or(Some(k)),
                        Name::Real(p) => r.path = p,
                    }
                }
                _ => {}
            }
        }
    }
    fn name(&self, p: &Path) -> Name {
        let is = |(dir, name, _): &&Made| p.parent() == Some(dir) && matches(name, &super::run::hide(&p.file_name().unwrap_or_default().to_string_lossy()).chars().collect::<Vec<_>>());
        if let Some((.., k)) = self.made.borrow().iter().find(is) { return Name::Far(*k); }
        if let Some(n) = self.seen.borrow().get(p) { return n.clone(); }
        let n = match self.disk.link(p) {
            Some(to) => Name::Link(to),
            // A Mac's disk takes a name in any case: the real one is the disk's.
            None if cfg!(target_os = "macos") => Name::Real(p.canonicalize().unwrap_or_else(|_| p.into())),
            None => Name::Real(p.into()),
        };
        self.seen.borrow_mut().insert(p.into(), n.clone());
        n
    }
    /// The name itself, a link not followed: what `rm` and `mv` take away.
    pub fn entry(&self, p: &Path) -> Real {
        let (Some(dir), Some(name)) = (p.parent(), p.file_name()) else { return self.real(p) };
        let mut r = self.real(dir);
        r.path.push(name);
        r
    }
    /// From here on `name` (or each name of that pattern) in this folder leads to what is on far mount `k`.
    pub fn leads_far(&self, dir: &Path, name: &str, k: usize) { let made = (self.real(dir).path, name.chars().collect(), k); self.made.borrow_mut().push(made); }
    /// Its real path, where it can be looked at.
    fn near(&self, p: &Path) -> Option<PathBuf> { Some(self.real(p)).filter(|r| r.through.is_none() && self.mounts.far(&r.path).is_none()).map(|r| r.path) }
    /// Is this a folder that is there? Of what is on a far mount only the mount's own folder is known to be.
    pub fn folder(&self, p: &Path) -> bool { match self.near(p) { Some(p) => self.disk.folder(&p), None => self.real(p).through.is_none() } }
    /// The paths a pattern names, or the pattern itself when none is there (as the shell takes it), or when it cannot be
    /// looked at. `magic` says which characters of it are a pattern's.
    pub fn glob(&self, p: &Path, magic: &dyn Fn(&str) -> bool) -> Vec<PathBuf> {
        let mut found = vec![PathBuf::from("/")];
        for c in p.components() {
            let Component::Normal(n) = c else { if c == Component::ParentDir { for f in &mut found { f.push(".."); } } continue };
            let name = n.to_string_lossy();
            if !magic(&name) { for f in &mut found { f.push(n); } continue; }
            let pat: Vec<char> = name.chars().collect();
            let mut next = vec![];
            for dir in &found {
                let Some(at) = self.near(dir) else { next.push(dir.join(n)); continue };
                for file in self.disk.names(&at).unwrap_or_default() {
                    if next.len() < 2000 && file.starts_with('.') == name.starts_with('.') && matches(&pat, &file.chars().collect::<Vec<_>>()) { next.push(dir.join(&file)); }
                }
            }
            if next.is_empty() { return vec![p.to_path_buf()]; }
            found = next;
        }
        found
    }
}
fn matches(pat: &[char], s: &[char]) -> bool {
    match pat.first() {
        None => s.is_empty(),
        Some('*') => (0..=s.len()).any(|k| matches(&pat[1..], &s[k..])),
        Some('?') => !s.is_empty() && matches(&pat[1..], &s[1..]),
        Some('[') => {
            let Some(end) = pat.iter().skip(2).position(|c| *c == ']').map(|k| k + 2) else { return s.first() == Some(&'[') && matches(&pat[1..], &s[1..]) };
            let Some(c) = s.first() else { return false };
            let (not, set) = if matches!(pat[1], '!' | '^') { (true, &pat[2..end]) } else { (false, &pat[1..end]) };
            let mut hit = false;
            let mut k = 0;
            while k < set.len() {
                if k + 2 < set.len() && set[k + 1] == '-' { hit |= set[k] <= *c && *c <= set[k + 2]; k += 3; } else { hit |= set[k] == *c; k += 1; }
            }
            hit != not && matches(&pat[end + 1..], &s[1..])
        }
        Some(p) => s.first() == Some(p) && matches(&pat[1..], &s[1..]),
    }
}
