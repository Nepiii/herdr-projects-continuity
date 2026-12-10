//! Relay a single remote agent terminal, with a local return key that closes only its SSH attachment.
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::process::CommandExt;
use std::process::Command;

pub fn attach(command: &str, args: &[String]) -> io::Result<()> {
    use crate::board::keys::key_name;
    let (mut master, slave) = pty()?;
    let mut child = unsafe {
        Command::new(command).args(args)
            .stdin(slave.try_clone()?).stdout(slave.try_clone()?).stderr(slave)
            .pre_exec(|| {
                if libc::setsid() == -1 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            }).spawn()?
    };
    let show = writeln!(io::stdout(), "{} returns to the board.\r", key_name("returnConversation"));
    let result = show.and_then(|_| relay(&mut master));
    // Closing the PTY disconnects only this SSH command and releases the remote attach.
    drop(master);
    if child.try_wait()?.is_none() { let _ = child.kill(); }
    child.wait()?;
    result
}

fn pty() -> io::Result<(File, File)> {
    let (mut master, mut slave) = (-1, -1);
    let mut size = size();
    if unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let (master, slave) = unsafe { (File::from_raw_fd(master), File::from_raw_fd(slave)) };
    for fd in [master.as_raw_fd(), slave.as_raw_fd()] {
        if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 { return Err(io::Error::last_os_error()); }
    }
    Ok((master, slave))
}

fn size() -> libc::winsize {
    let mut size = libc::winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 };
    unsafe { libc::ioctl(0, libc::TIOCGWINSZ, &mut size); }
    size
}

/// F12 arrives as a function-key sequence or as a CSI-u key in extended reporting.
const RETURN: [&[u8]; 5] = [b"\x1b[24~", b"\x1b[24;1~", b"\x1b[57375u", b"\x1b[57375;1u", b"\x1b[57375;1:1u"];

#[derive(Default)]
struct Input { pending: Vec<u8> }
impl Input {
    fn forward(&mut self, bytes: &[u8], sink: &mut impl Write) -> io::Result<bool> {
        self.pending.extend_from_slice(bytes);
        for i in 0..self.pending.len() {
            let suffix = &self.pending[i..];
            if RETURN.iter().any(|key| suffix.starts_with(key)) {
                sink.write_all(&self.pending[..i])?;
                return Ok(false);
            }
            if RETURN.iter().any(|key| key.starts_with(suffix)) {
                sink.write_all(&self.pending[..i])?;
                self.pending.drain(..i);
                return Ok(true);
            }
        }
        self.flush(sink)?;
        Ok(true)
    }
    fn flush(&mut self, sink: &mut impl Write) -> io::Result<()> {
        sink.write_all(&self.pending)?;
        self.pending.clear();
        Ok(())
    }
}

fn relay(master: &mut File) -> io::Result<()> {
    let mut output = io::stdout().lock();
    let mut input = Input::default();
    let mut buf = [0u8; 8192];
    let fd = master.as_raw_fd();
    let mut last = (0, 0, 0, 0);
    while !super::STOP.load(std::sync::atomic::Ordering::SeqCst) {
        let area = size();
        let dims = (area.ws_row, area.ws_col, area.ws_xpixel, area.ws_ypixel);
        if dims != last { unsafe { libc::ioctl(fd, libc::TIOCSWINSZ, &area); } last = dims; }
        let mut fds = [libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 }, libc::pollfd { fd, events: libc::POLLIN, revents: 0 }];
        let ready = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, 80) };
        if ready < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted { continue; }
            return Err(error);
        }
        if fds[0].revents != 0 {
            let n = unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) };
            if n == 0 { break; }
            if n < 0 { return Err(io::Error::last_os_error()); }
            if !input.forward(&buf[..n as usize], master)? { break; }
        } else if ready == 0 { input.flush(master)?; }
        if fds[1].revents != 0 {
            let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 { break; } // Linux gives EIO and macOS gives EOF when the child closes its side
            output.write_all(&buf[..n as usize])?;
            output.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_return_key_is_consumed_by_this_attachment_even_when_split() {
        for key in RETURN {
            let mut input = Input::default();
            let mut remote = Vec::new();
            assert!(input.forward(b"question", &mut remote).unwrap());
            for byte in &key[..key.len() - 1] { assert!(input.forward(&[*byte], &mut remote).unwrap()); }
            assert!(!input.forward(&[key[key.len() - 1], b'q'], &mut remote).unwrap());
            assert_eq!(remote, b"question");
        }
    }
}
