//! What the repo would publish, read from git, not from the copy on disk: every file of git's index as the index
//! holds it (a symbolic link: the path it points to, as git keeps it), and every new file not ignored, as it is on
//! disk (it is published once it is added). Paths read with `-z`, as they are, never quoted.
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let o = Command::new("git").arg("-C").arg(root).args(args).output().map_err(|e| format!("git {} failed: {e}", args[0]))?;
    if !o.status.success() { return Err(format!("git {} failed: {}", args[0], String::from_utf8_lossy(&o.stderr).trim())); }
    Ok(o.stdout)
}
fn split_z(b: &[u8]) -> impl Iterator<Item = &[u8]> { b.split(|c| *c == 0).filter(|f| !f.is_empty()) }

/// Every file the repo at `root` would publish: (path, content).
pub fn files_at(root: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    // The index: `<mode> <blob> <stage>\t<path>`; a conflict's every side is read.
    let staged = git(root, &["ls-files", "-z", "--stage"])?;
    let mut entries: Vec<(String, String)> = split_z(&staged).filter_map(|e| {
        let tab = e.iter().position(|c| *c == b'\t')?;
        let head = String::from_utf8_lossy(&e[..tab]).into_owned();
        let mut w = head.split(' ');
        let (mode, blob) = (w.next()?, w.next()?);
        (mode != "160000").then(|| (String::from_utf8_lossy(&e[tab + 1..]).into_owned(), blob.to_string())) // a submodule is another repo
    }).collect();
    entries.sort(); entries.dedup();
    let mut out = blobs(root, &entries)?;
    for f in split_z(&git(root, &["ls-files", "-z", "--others", "--exclude-standard"])?) {
        let f = String::from_utf8_lossy(f).into_owned();
        let p = root.join(&f);
        let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
        let bytes = if m.file_type().is_symlink() { std::fs::read_link(&p).map(|t| t.into_os_string().into_encoded_bytes()).unwrap_or_default() }
            else if m.is_file() { std::fs::read(&p).unwrap_or_default() } else { continue };
        out.push((f, bytes));
    }
    Ok(out)
}

/// The content of these blobs of the index, read in one `git cat-file --batch`.
fn blobs(root: &Path, entries: &[(String, String)]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut c = Command::new("git").arg("-C").arg(root).args(["cat-file", "--batch"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|e| format!("git cat-file failed: {e}"))?;
    let ask: String = entries.iter().map(|(_, b)| format!("{b}\n")).collect();
    let mut stdin = c.stdin.take().unwrap();
    let writer = std::thread::spawn(move || { let _ = stdin.write_all(ask.as_bytes()); });
    let o = c.wait_with_output().map_err(|e| format!("git cat-file failed: {e}"))?;
    let _ = writer.join();
    if !o.status.success() { return Err(format!("git cat-file failed: {}", String::from_utf8_lossy(&o.stderr).trim())); }
    let (mut at, b, mut out) = (0, &o.stdout, vec![]);
    for (path, _) in entries {
        let nl = b[at..].iter().position(|c| *c == b'\n').ok_or("git cat-file: its answer is cut short")? + at;
        let head = String::from_utf8_lossy(&b[at..nl]).into_owned();
        let size: usize = head.rsplit(' ').next().and_then(|s| s.parse().ok()).ok_or_else(|| format!("git cat-file cannot read {path}: {head}"))?;
        let start = nl + 1;
        if b.len() < start + size { return Err("git cat-file: its answer is cut short".into()); }
        out.push((path.clone(), b[start..start + size].to_vec()));
        at = start + size + 1;
    }
    Ok(out)
}
