//! The board's machines as one command read them, so that what it prints names each task as it meant it. A command
//! names another machine's task by that machine's name (`vm-a:web/1`, `vm-a: proj/1 is archived`); a name the herdr
//! registry gave another machine, or took away, between the command's own readings and its printing would then name
//! another task. Such a name is printed as the address of the machine the command meant (`me@vm-a.lan:web/1`), or as
//! `?vm-a` when its readings did not agree, which no command takes for a machine (docs/other-machines.md).
use super::Machine;
use std::cell::RefCell;

thread_local! { static SEEN: RefCell<Vec<Vec<Machine>>> = const { RefCell::new(Vec::new()) }; }
/// At most this many different readings are kept (a board that runs for days reads them again and again).
const KEPT: usize = 8;

/// A command starts: none of its readings yet.
pub fn start() { SEEN.with(|s| s.borrow_mut().clear()); }
/// A reading of the board's machines, kept when it differs from the last one.
pub fn note(all: Vec<Machine>) -> Vec<Machine> {
    SEEN.with(|s| {
        let mut s = s.borrow_mut();
        if s.last() != Some(&all) { s.push(all.clone()); }
        if s.len() > KEPT { s.remove(0); }
    });
    all
}
/// Did this command read a machine of this name: is `label: …` another machine's words?
pub fn was_named(label: &str) -> bool { SEEN.with(|s| s.borrow().iter().flatten().any(|m| m.label == label)) }

/// Each name this command read that does not name the same machines now, with what to say instead.
fn moved(now: &[Machine]) -> Vec<(String, String)> {
    let seen = SEEN.with(|s| s.borrow().clone());
    let targets = |r: &[Machine], l: &str| { let mut t: Vec<String> = r.iter().filter(|m| m.label == l).map(|m| m.target.clone()).collect(); t.sort(); t };
    let mut labels: Vec<String> = seen.iter().flatten().map(|m| m.label.clone()).collect();
    labels.sort(); labels.dedup();
    labels.into_iter().filter_map(|l| {
        let was: Vec<Vec<String>> = seen.iter().map(|r| targets(r, &l)).collect();
        if was.iter().all(|t| *t == targets(now, &l)) { return None; }
        let one = was.first().filter(|one| one.len() == 1 && was.iter().all(|t| t == *one)).and_then(|one| address(&one[0]));
        Some((l.clone(), one.unwrap_or(format!("?{l}"))))
    }).collect()
}
/// A machine's address, which no machine's name can be (it holds an `@`): `me@vm-a.lan` of `ssh://me@vm-a.lan:2200`.
pub fn address(target: &str) -> Option<String> {
    let (user, host) = target.trim_start_matches("ssh://").rsplit_once('@')?;
    let host = host.split(':').next().unwrap_or("");
    (!user.is_empty() && !host.is_empty() && !host.starts_with('[')).then(|| format!("{user}@{host}"))
}
/// What a command prints, its machines named as it meant them: a name the registry changed meanwhile is said as the
/// machine's address, with a line that says why (not in JSON). Every `vm-a:` before a task this program names is,
/// never one in another machine's own words: in a line it sent (`vm-a: …`) or a line of its task (`vm-a:web/1 …` in
/// `list`) only the name it starts with, and in its answer (`far`, a reading of its task) or in `list --json` only
/// each `id` and `machine`.
pub fn as_now(text: &str, json: bool, far: bool) -> String {
    if SEEN.with(|s| s.borrow().is_empty()) { return text.to_string(); }
    let theirs = far || text.trim_start().starts_with('[');
    let mut out = text.to_string();
    for (label, instead) in moved(&super::listed_machines().unwrap_or_default()) {
        let l = regex::escape(&label);
        let fields: Vec<regex::Regex> = [format!("^(){l}(:)"), format!(r#"("id": "){l}(:)"#), format!(r#"("machine": "){l}(")"#)].iter().map(|r| regex::Regex::new(r).unwrap()).collect();
        let every = regex::Regex::new(&format!(r#"(^|[^A-Za-z0-9_.@?\-]){l}(:[A-Za-z0-9#])"#)).unwrap();
        let mut said = false;
        out = out.split('\n').map(|line| {
            let starts = line.split_once(':').is_some_and(|(x, _)| was_named(x));
            let new = if theirs || starts { fields.iter().fold(line.to_string(), |l, r| r.replace_all(&l, format!("${{1}}{instead}${{2}}").as_str()).to_string()) }
                else { every.replace_all(line, format!("${{1}}{instead}${{2}}").as_str()).to_string() };
            said |= new != line;
            new
        }).collect::<Vec<_>>().join("\n");
        if said && !json { out.push_str(&format!("\nThe board's machines changed while this ran: {label} is said here as {instead}.")); }
    }
    out
}
