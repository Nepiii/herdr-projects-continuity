//! Git plumbing, and repos: the first part of a task's id.
use super::files::*;
use crate::err::Res;
use crate::json::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

// ---- git plumbing -----------------------------------------------------------------------------------------------------
/// Set to 0 for every git the board runs: one that only reads (`status`, `diff`) then never takes the index's lock to
/// note what it saw. A git that writes takes it all the same.
pub const NO_READ_LOCKS: (&str, &str) = ("GIT_OPTIONAL_LOCKS", "0");
/// `git <args>` in a folder: its output, trimmed, or the error it said.
pub fn git_out(cwd: &Path, args: &[&str]) -> Res<String> {
    let out = Command::new("git").args(args).current_dir(cwd).env(NO_READ_LOCKS.0, NO_READ_LOCKS.1).stdin(Stdio::null()).output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(crate::err::Error::new(if err.is_empty() { format!("git {} failed", args.join(" ")) } else { err }));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
pub fn git_ok(cwd: &Path, args: &[&str]) -> bool { git_out(cwd, args).is_ok() }
/// Whether git, run in `cwd`, takes `folder/.git` for a repo: a file that points elsewhere always stops its search, a
/// folder only when it holds one (as git's own `is_git_directory`, its variables heeded: an empty one is passed over).
/// Read here, not asked of git: the board asks it for every task it draws.
fn holds_repo(folder: &Path, cwd: &Path) -> bool {
    use std::os::unix::ffi::OsStringExt;
    let git = folder.join(".git");
    let Ok(m) = fs::metadata(&git) else { return false };
    if !m.is_dir() { return true; }
    let told = |k: &str| std::env::var_os(k).map(|v| if v.is_empty() { PathBuf::from("/dev/null") } else { cwd.join(v) });
    let common = told("GIT_COMMON_DIR").unwrap_or_else(|| match fs::read(git.join("commondir")) {
        // Only the line's end is taken off, as git does: a name may end in a space, or not be UTF-8.
        Ok(mut c) => { while c.ends_with(b"\n") || c.ends_with(b"\r") { c.pop(); } git.join(std::ffi::OsString::from_vec(c)) }
        Err(_) => git.clone(),
    });
    let objects = told("GIT_OBJECT_DIRECTORY").unwrap_or_else(|| common.join("objects"));
    valid_head(&git.join("HEAD")) && objects.is_dir() && common.join("refs").is_dir()
}
/// A HEAD as git wants one: a link into refs/, `ref: refs/…`, or a commit's whole name.
fn valid_head(head: &Path) -> bool {
    if let Ok(to) = fs::read_link(head) { return to.starts_with("refs"); }
    let Ok(text) = fs::read(head) else { return false };
    match text.strip_prefix(b"ref:") {
        Some(r) => r.trim_ascii_start().starts_with(b"refs/"),
        None => text.iter().take_while(|b| b.is_ascii_hexdigit()).count() >= 40,
    }
}
/// The folder whose `.git` is a repo to git, going up from `folder`.
fn repo_root(folder: &Path) -> Option<PathBuf> {
    let start = absolute(folder);
    start.ancestors().find(|d| holds_repo(d, &start)).map(Path::to_path_buf)
}
/// The same; the folder itself when there is none.
pub fn git_root(folder: &Path) -> PathBuf { repo_root(folder).unwrap_or_else(|| absolute(folder)) }
/// A checkout's own git folder and the one its worktrees share, as git says: the same for a main checkout (its `.git`
/// a folder, or a file pointing elsewhere, as `--separate-git-dir` and submodules make), not for a linked worktree.
fn git_dirs(root: &Path) -> Option<(PathBuf, PathBuf)> {
    let out = git_out(root, &["rev-parse", "--path-format=absolute", "--git-dir", "--git-common-dir"]).ok()?;
    let mut l = out.lines().map(|x| real(Path::new(x.trim())));
    Some((l.next()?, l.next()?))
}
/// The primary checkout of a folder: for a linked worktree, the repo it belongs to: the known repo whose checkout's
/// `.git` file points at the git folder they share, else the checkout that git folder names (a submodule's), else the
/// folder that holds that git folder as its `.git`.
pub fn primary_root(folder: &Path) -> PathBuf {
    let root = git_root(folder);
    if !fs::metadata(root.join(".git")).map(|m| m.is_file()).unwrap_or(false) { return root; }
    let Some((own, common)) = git_dirs(&root) else { return root };
    if own == common { return root; }
    let main = |p: &PathBuf| p.join(".git").is_file() && git_dirs(p).map(|(o, c)| o == c && c == common).unwrap_or(false);
    if let Some(p) = known_repos().values().map(|v| PathBuf::from(text(v))).find(main) { return p; }
    let named = git_out(&root, &["config", "--file", &common.join("config").display().to_string(), "core.worktree"]).ok().map(|w| real(&common.join(w)));
    if let Some(p) = named.filter(main) { return p; }
    if common.file_name().map(|n| n == ".git").unwrap_or(false) { if let Some(p) = common.parent() { return p.to_path_buf(); } }
    root
}
pub fn is_repo(folder: &Path) -> bool { repo_root(folder).is_some() }
/// Whether tasks in a repo's folder get worktrees of their own: git works there, its `.git` a folder or a file. (A
/// repo's folder is its main checkout, or a linked worktree whose main checkout git cannot name: one of a
/// `--separate-git-dir` repo first seen from there.)
pub fn can_worktree(folder: &Path) -> bool {
    repo_root(folder).is_some_and(|root| root.join(".git").is_dir() || git_dirs(&root).is_some())
}
/// The branch a checkout is on, or the start of its commit when it is on none.
pub fn branch_of(folder: &Path) -> String {
    let mut git = folder.join(".git");
    if fs::metadata(&git).map(|m| m.is_file()).unwrap_or(false) {
        let Some(text) = read_text(&git) else { return String::new() };
        git = folder.join(text.trim().trim_start_matches("gitdir:").trim());
    }
    let Some(head) = read_text(&git.join("HEAD")) else { return String::new() };
    let head = head.trim();
    match head.strip_prefix("ref: refs/heads/") { Some(b) => b.to_string(), None => head.chars().take(8).collect() }
}

// ---- repos: the first part of a task's id -----------------------------------------------------------------------------
fn repos_file() -> PathBuf { data_dir().join("repos.json") }
/// Every repo the board knows: its name on the board, and its folder.
/// Read again only when the file changed (it is written whole, under a new name): one look at the tasks asks it for
/// every task.
pub fn known_repos() -> Obj {
    use std::os::unix::fs::MetadataExt;
    static SEEN: std::sync::Mutex<Option<((PathBuf, u64, i64, i64, u64), Obj)>> = std::sync::Mutex::new(None);
    let f = repos_file();
    let Ok(m) = fs::metadata(&f) else { return Obj::new() };
    let key = (f.clone(), m.ino(), m.mtime(), m.mtime_nsec(), m.len());
    let mut seen = SEEN.lock().unwrap();
    if let Some((k, o)) = seen.as_ref() { if *k == key { return o.clone(); } }
    let o = read_obj(&f).unwrap_or_default();
    *seen = Some((key, o.clone()));
    o
}
/// The projects this machine knows: its repos whose folder is there, its archived ones left out. The Coordinators
/// filter lists the coordinator of each, started or not (this machine's, and as another machine sends them).
pub fn projects() -> Vec<String> {
    let archived = super::archived_repos::archived_repos();
    known_repos().iter().filter(|(r, f)| !archived.contains_key(*r) && Path::new(&text(f)).is_dir()).map(|(r, _)| r.clone()).collect()
}
fn real(p: &Path) -> PathBuf { fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()) }
/// The repo a folder belongs to, named on first sight, with its short key given then (store/keys_given.rs).
pub fn repo_of(folder: &Path) -> Res<(String, PathBuf)> {
    let root = primary_root(folder);
    let found = with_lock("repos", || {
        let mut map = known_repos();
        let found = map.iter().find(|(_, v)| { let p = PathBuf::from(text(v)); p == root || real(&p) == real(&root) }).map(|(k, _)| k.clone());
        let name = match found {
            Some(n) => n,
            None => {
                let base: String = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                    .chars().map(|c| if c.is_ascii_alphanumeric() || "_.+-".contains(c) { c } else { '-' }).take(28).collect();
                let base = if base.is_empty() { "home".to_string() } else { base };
                let mut name = base.clone();
                let mut n = 2;
                while map.contains_key(&name) || name == "dispatch" { name = format!("{base}-{n}"); n += 1; }
                map.insert(name.clone(), Value::String(root.display().to_string()));
                write_json(&repos_file(), &Value::Object(map))?;
                name
            }
        };
        Ok((name, root.clone()))
    })?;
    super::keys_given::give_keys(Some(&found.0)); // at once, and again where it was taken away
    Ok(found)
}
/// The folder of a task's repo (its primary checkout); the home folder for a task in none.
pub fn folder_of(id: &str) -> PathBuf {
    let repo = id.split('/').next().unwrap_or("");
    known_repos().get(repo).map(|v| PathBuf::from(text(v))).unwrap_or_else(user_home)
}
/// Where a task's agent runs: its worktree when it has one, else the repo folder.
pub fn cwd_of(t: &Obj) -> PathBuf {
    let wt = t.s("worktree");
    if !wt.is_empty() && Path::new(wt).exists() { PathBuf::from(wt) } else { folder_of(t.s("id")) }
}
fn expand_home(s: &str) -> PathBuf {
    if s == "~" { user_home() } else if let Some(rest) = s.strip_prefix("~/") { user_home().join(rest) } else { absolute(Path::new(s)) }
}
/// A repo given by its name on the board, or by a folder path ("~" is your home folder).
pub fn folder_for(reference: &str, fallback: &Path) -> Res<PathBuf> {
    let want = reference.trim();
    if want.is_empty() { return Ok(fallback.to_path_buf()); }
    let map = known_repos();
    if let Some((_, v)) = map.iter().find(|(k, _)| k.to_lowercase() == want.to_lowercase()) { return Ok(PathBuf::from(text(v))); }
    let dir = expand_home(want);
    if (want.starts_with('/') || want.starts_with('~') || want.starts_with('.')) && dir.exists() { return Ok(dir); }
    let mut bases: Vec<PathBuf> = map.values().filter_map(|p| PathBuf::from(text(p)).parent().map(|x| x.to_path_buf())).collect();
    bases.push(fallback.parent().map(|p| p.to_path_buf()).unwrap_or_else(user_home));
    bases.push(user_home().join("dev"));
    bases.push(user_home());
    let mut seen = std::collections::HashSet::new();
    for base in bases.into_iter().filter(|b| seen.insert(b.clone())) {
        let guess = base.join(want);
        if guess.is_dir() { return Ok(guess); }
    }
    let names: Vec<&String> = map.keys().collect();
    crate::fail!("No repo or folder \"{want}\". Known repos: {}. A full path works too.", if names.is_empty() { "none yet".into() } else { names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ") })
}
/// `git <args>` with its status, output and error output, whatever it ended with; never asks for a password. Stopped
/// at `timeout_ms`, it says so in git's own name (`git push did not end within 2m`), never as herdr's.
pub fn git_full(cwd: &Path, args: &[&str], timeout_ms: u64) -> (i32, String, String) {
    let child = Command::new("git").args(args).current_dir(cwd).env("GIT_TERMINAL_PROMPT", "0").env(NO_READ_LOCKS.0, NO_READ_LOCKS.1).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let late = |e: crate::herdr::cli::HerdrError| if e.code == "timeout" { stopped(&format!("git {}", args.first().unwrap_or(&"")), timeout_ms) } else { e.message };
    match child.map_err(|e| e.to_string()).and_then(|c| crate::herdr::cli::wait_with_timeout(c, timeout_ms).map_err(late)) {
        Ok(r) => (r.status, r.stdout, r.stderr),
        Err(e) => (-1, String::new(), e),
    }
}
/// The words of a command stopped at its time: `git_full`'s error holds them.
pub const TIMED_OUT: &str = "did not end within";
/// "git push did not end within 2m": a command stopped at its time limit, the limit as a setting writes it.
pub fn stopped(what: &str, ms: u64) -> String {
    let span = if ms % 3_600_000 == 0 { format!("{}h", ms / 3_600_000) } else if ms % 60_000 == 0 { format!("{}m", ms / 60_000) } else { format!("{}s", (ms as f64 / 1000.0).round() as u64) };
    format!("{what} {TIMED_OUT} {span}")
}
/// `git <args>` that may take a while (a fetch, a push): its output, or what it said.
pub fn git_slow(cwd: &Path, args: &[&str], timeout_ms: u64) -> Res<String> {
    let (status, out, err) = git_full(cwd, args, timeout_ms);
    if status != 0 { return Err(crate::err::Error::new([out.trim(), err.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"))); }
    Ok(out.trim().to_string())
}
