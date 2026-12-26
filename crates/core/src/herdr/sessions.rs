//! Which herdr sessions of this machine run, and which exist at all. Verified on herdr 0.9.5: a session that is stopped
//! loses its socket and keeps `session.json` beside it (what it had open, for its next start; none when nothing was); one
//! that was killed leaves its socket there, answering nobody. The default session is always in `herdr session list`,
//! also where it was never used, so that list does not say which exist.
use super::cli::{config_home, fake, same_socket, socket_exists};
use std::path::Path;

/// Does a herdr run behind this socket?
pub fn running(socket: &str) -> bool { socket_exists(socket) && (fake().is_some() || answers(socket)) }
/// Does anyone take a call on this socket? Never waits: a server too busy to take it now is there all the same.
pub fn answers(socket: &str) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let path = Path::new(socket).as_os_str().as_bytes();
    // SAFETY: plain system calls on a descriptor of our own, closed here; the address is zeroed, and the path fits in it
    // with its closing zero.
    unsafe {
        let mut to: libc::sockaddr_un = std::mem::zeroed();
        if path.len() >= to.sun_path.len() { return false; }
        to.sun_family = libc::AF_UNIX as libc::sa_family_t;
        for (a, b) in to.sun_path.iter_mut().zip(path) { *a = *b as libc::c_char; }
        let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0);
        if fd < 0 { return true; } // nothing learned: never taken for gone
        libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK);
        let r = libc::connect(fd, (&raw const to).cast(), std::mem::size_of::<libc::sockaddr_un>() as libc::socklen_t);
        let why = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        libc::close(fd);
        r == 0 || ![libc::ECONNREFUSED, libc::ENOENT].contains(&why)
    }
}
/// Neither running nor kept by herdr for its next start: nothing says this session will be back.
pub fn gone(socket: &str) -> bool { !running(socket) && !Path::new(socket).with_file_name("session.json").exists() }
/// The sessions of this machine that run: herdr's default one, the named ones, and those of `more` (a socket elsewhere).
pub fn all_running(more: &[&str]) -> Vec<String> {
    let base = config_home().join("herdr");
    let mut named: Vec<String> = std::fs::read_dir(base.join("sessions")).map(|d| d.flatten().map(|e| e.path().join("herdr.sock").display().to_string()).collect()).unwrap_or_default();
    named.sort();
    let mut out: Vec<String> = vec![];
    for s in std::iter::once(base.join("herdr.sock").display().to_string()).chain(named).chain(more.iter().map(|s| s.to_string())) {
        if running(&s) && !out.iter().any(|x| same_socket(x, &s)) { out.push(s); }
    }
    out
}
/// The session of a command that names none (one another machine sends over SSH): the default one while it runs, else
/// the only one that does.
pub fn unnamed(default: String) -> String {
    if running(&default) { return default; }
    match <[String; 1]>::try_from(all_running(&[])) { Ok([only]) => only, Err(_) => default }
}
