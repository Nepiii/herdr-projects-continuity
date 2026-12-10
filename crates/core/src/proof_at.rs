//! Whether a proof taken on an earlier commit still holds at the head (docs/proof-after-merge.md): only when no file the
//! branch changed up to that commit changed between it and the head, as git names both. In doubt, it is stale.
use crate::store::repos::git_out;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Stdio};

fn short(c: &str) -> String { c.chars().take(7).collect() }
/// The paths `git diff --name-only -z` gives, as git's raw bytes: never decoded, trimmed, quoted nor made relative.
fn names(dir: &Path, from: &str, to: &str) -> Result<BTreeSet<Vec<u8>>, String> {
    let out = Command::new("git").args(["diff", "--name-only", "--no-renames", "--ignore-submodules=none", "-z", from, to]).current_dir(dir).stdin(Stdio::null()).output();
    let out = out.map_err(|e| format!("git diff illisible ({e})"))?;
    if !out.status.success() { return Err(format!("git diff illisible ({})", String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or(""))); }
    Ok(out.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()).map(<[u8]>::to_vec).collect())
}
/// Ok: the proof made at `proved` (V) holds for `head` (H). `lands` is where the task lands (main). The branch's files
/// are those it changed up to H, `git diff merge-base(lands, H)..H`, and up to V; the proof is stale when one of them is
/// in `git diff V..H`, always from V: only main's changes to other files pass. Anything git cannot say makes it stale
/// too (Err, with why).
pub fn holds(dir: &Path, proved: &str, head: &str, lands: &str) -> Result<(), String> {
    if proved.is_empty() || head.is_empty() { return Err("commit de la preuve inconnu".into()); }
    if proved == head { return Ok(()); }
    if lands.is_empty() { return Err("branche d'arrivée inconnue".into()); }
    if git_out(dir, &["merge-base", "--is-ancestor", proved, head]).is_err() { return Err(format!("{} n'est pas sous la tête {}", short(proved), short(head))); }
    let base = |c: &str| git_out(dir, &["merge-base", lands, c]).map(|b| b.trim().to_string()).map_err(|e| format!("merge-base illisible ({})", e.msg.lines().next().unwrap_or("")));
    let mut branch = names(dir, &base(proved)?, proved)?;
    branch.extend(names(dir, &base(head)?, head)?);
    let changed = names(dir, proved, head)?;
    let hit: Vec<String> = changed.intersection(&branch).map(|p| String::from_utf8_lossy(p).into_owned()).collect();
    if hit.is_empty() { return Ok(()); }
    Err(format!("modifié depuis {} : {}{}", short(proved), hit.iter().take(5).map(String::as_str).collect::<Vec<_>>().join(", "), if hit.len() > 5 { ", …" } else { "" }))
}
/// The newest commit of the branch (`lands..head`, `head` first) for which `has` says a proof exists, and whether it
/// holds for `head`. None: no proof on any commit of the branch.
pub fn newest(dir: &Path, head: &str, lands: &str, has: impl Fn(&str) -> bool) -> Option<(String, Result<(), String>)> {
    if has(head) { return Some((head.to_string(), Ok(()))); }
    if lands.is_empty() { return None; }
    let list = git_out(dir, &["rev-list", &format!("{lands}..{head}")]).ok()?;
    let c = list.lines().map(str::trim).find(|c| !c.is_empty() && has(c))?;
    Some((c.to_string(), holds(dir, c, head, lands)))
}
