//! The processor time a process's ended children used, with its name and its parent: from the kernel
//! (`proc_pid_rusage`) on macOS, from /proc on Linux.

pub struct Spent { pub name: String, pub parent: i32, /** Nanoseconds. */ pub children: i64 }

#[cfg(target_os = "macos")]
pub fn spent(pid: i32) -> Option<Spent> {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    if unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, &mut info as *mut _ as *mut libc::c_void, size) } != size { return None; }
    let mut used: libc::rusage_info_v1 = unsafe { std::mem::zeroed() };
    if unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V1, &mut used as *mut _ as *mut libc::rusage_info_t) } != 0 { return None; }
    let mut scale: libc::mach_timebase_info = unsafe { std::mem::zeroed() };
    #[allow(deprecated)]
    if unsafe { libc::mach_timebase_info(&mut scale) } != 0 || scale.denom == 0 { return None; }
    let name = info.pbi_comm.iter().take_while(|c| **c != 0).map(|c| *c as u8 as char).collect();
    let ticks = (used.ri_child_user_time + used.ri_child_system_time) as i128;
    Some(Spent { name, parent: info.pbi_ppid as i32, children: (ticks * scale.numer as i128 / scale.denom as i128) as i64 })
}
#[cfg(not(target_os = "macos"))]
pub fn spent(pid: i32) -> Option<Spent> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (open, close) = (stat.find('(')?, stat.rfind(')')?);
    let rest: Vec<&str> = stat[close + 1..].split_whitespace().collect();
    let field = |k: usize| rest.get(k).and_then(|v| v.parse::<i64>().ok());
    let a_second = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if a_second <= 0 { return None; }
    Some(Spent { name: stat[open + 1..close].to_string(), parent: field(1)? as i32, children: (field(13)? + field(14)?) * (1_000_000_000 / a_second) })
}
