//! A helper of the agent that writes nothing out: an MCP server it reaches over ssh (`ssh -o BatchMode=yes … mcp
//! <project>`). Its input is a socket whose other end the agent's group holds, its errors go to that group too, and
//! its output is `/dev/null`; and it is the agent's own child. All four, or it is no helper: a dev server or a command
//! you started has its output on the terminal, a file or a pipe of its own, its input elsewhere, or another parent
//! (a shell). Unknown counts as no helper. A test answers for its own processes (cli.rs: `Fake`).
use std::process::Command;

/// What one standard stream is wired to: a socket or a pipe whose other end a process of the agent's group holds,
/// `/dev/null`, or anything else (the terminal, a file, closed, another process).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End { Socket, Pipe, Null, Other }
/// A process's input, output and errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Streams { pub input: End, pub output: End, pub errors: End }

/// The rule, on what was read: a socket in, nothing out, errors back to the agent, and the agent as its parent.
pub fn quiet(s: Streams, parent: Option<i64>, agent: &[i64]) -> bool {
    s.input == End::Socket && matches!(s.errors, End::Socket | End::Pipe) && s.output == End::Null && parent.is_some_and(|p| agent.contains(&p))
}
/// Is `pid`, a process of `group`, such a helper of the agent (its processes `agent`: the group's lead, the program
/// by its name)?
pub fn is_quiet_helper(pid: i64, group: &[i64], agent: &[i64]) -> bool {
    let p = parent(pid);
    if !p.is_some_and(|p| agent.contains(&p)) { return false; }
    streams(pid, group).is_some_and(|s| quiet(s, p, agent))
}
/// The process that started `pid`, where the system tells (Linux: /proc; macOS: the kernel's record of it).
pub fn parent(pid: i64) -> Option<i64> {
    if let Some(f) = super::cli::fake() { return f.parent(pid); }
    real_parent(pid)
}
pub fn real_parent(pid: i64) -> Option<i64> {
    #[cfg(target_os = "macos")] {
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
        if unsafe { libc::proc_pidinfo(pid as i32, libc::PROC_PIDTBSDINFO, 0, &mut info as *mut _ as *mut libc::c_void, size) } != size { return None; }
        Some(info.pbi_ppid as i64)
    }
    #[cfg(not(target_os = "macos"))] {
        let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        s[s.rfind(')')? + 2..].split_whitespace().nth(1)?.parse().ok()
    }
}
/// Its three streams, where the system tells.
pub fn streams(pid: i64, group: &[i64]) -> Option<Streams> {
    if let Some(f) = super::cli::fake() { return f.streams(pid, group); }
    real_streams(pid, group)
}
pub fn real_streams(pid: i64, group: &[i64]) -> Option<Streams> { if cfg!(target_os = "linux") { linux(pid, group) } else { lsof(pid, group) } }

fn linux(pid: i64, group: &[i64]) -> Option<Streams> {
    use super::procs::{held_linux, link, theirs_linux};
    let (i, o, e) = (link(pid, "0")?, link(pid, "1")?, link(pid, "2")?);
    let theirs = theirs_linux(pid, group);
    let mut peers = None;
    let mut end = |l: Option<String>| -> End {
        let Some(l) = l else { return End::Other };
        if l == "/dev/null" { return End::Null; }
        if !held_linux(&l, &theirs, &mut peers) { return End::Other; }
        if l.starts_with("socket:[") { End::Socket } else { End::Pipe }
    };
    Some(Streams { input: end(i), output: end(o), errors: end(e) })
}
/// macOS: `lsof` names each file's type (`unix`, `PIPE`), a socket's or pipe's own address (`d`) and its other end's
/// (`n->0x…`).
fn lsof(pid: i64, group: &[i64]) -> Option<Streams> {
    let pids: Vec<String> = group.iter().chain((!group.contains(&pid)).then_some(&pid)).map(|p| p.to_string()).collect();
    let o = Command::new("lsof").args(["-n", "-P", "-p", &pids.join(","), "-F", "pftdn"]).output().ok()?;
    if o.stdout.is_empty() { return None; }
    let (mut p, mut fd, mut ty) = (0i64, String::new(), String::new());
    let mut own: Vec<(String, String, String)> = vec![]; // (fd, type, name)
    let mut theirs: Vec<String> = vec![];
    for l in String::from_utf8_lossy(&o.stdout).lines() {
        let (k, v) = l.split_at(1.min(l.len()));
        match k {
            "p" => p = v.parse().unwrap_or(0),
            "f" => { fd = v.to_string(); ty.clear(); }
            "t" => ty = v.to_string(),
            "d" if p != pid => theirs.push(v.to_string()),
            "n" if p == pid && ["0", "1", "2"].contains(&fd.as_str()) => own.push((fd.clone(), ty.clone(), v.to_string())),
            _ => {}
        }
    }
    let end = |f: &str| -> End {
        let Some((_, ty, name)) = own.iter().find(|(x, _, _)| x == f) else { return End::Other };
        if name == "/dev/null" { return End::Null; }
        match name.strip_prefix("->") { Some(peer) if theirs.iter().any(|t| t == peer) => if ty == "unix" { End::Socket } else { End::Pipe }, _ => End::Other }
    };
    Some(Streams { input: end("0"), output: end("1"), errors: end("2") })
}
