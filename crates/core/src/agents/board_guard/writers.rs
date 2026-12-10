//! The programs that write the files their words name (`tee`, `cp`, `mv`, `sed -i` and their kin), and which of their
//! words those are.
use super::run::{basename, plain, Run};

pub const SHELLS: &[&str] = &["bash", "sh", "zsh", "dash", "ksh"];
/// Every word that is no flag names a file they write, make or take away.
const ALL: &[&str] = &["tee", "touch", "mkdir", "rmdir", "rm", "unlink", "truncate", "mv", "ln"];
/// The last word is where they write.
const LAST: &[&str] = &["cp", "install", "rsync"];
const EDITORS: &[&str] = &["sed", "gsed", "perl"];
/// Programs that run the command in their words.
const RUNNERS: &[&str] = &["sudo", "env", "nohup", "command", "exec", "builtin", "nice", "timeout", "gtimeout", "xargs", "stdbuf", "caffeinate", "setsid"];

pub fn runs_another(name: &str) -> bool { RUNNERS.contains(&name) }
pub fn known(name: &str) -> bool { runs_another(name) || ["dd", "find", "cd", "eval"].contains(&name) || [SHELLS, ALL, LAST, EDITORS].iter().any(|l| l.contains(&name)) }
/// The files this command writes, told to the run.
pub fn written(run: &mut Run, name: &str, args: &[Vec<String>]) {
    if ALL.contains(&name) && !["mv", "ln"].contains(&name) {
        // Exactly `mkdir -p <its own task's folder>`, that folder there: it makes nothing.
        if let [p, dir] = args { if name == "mkdir" && p[..] == ["-p"] && dir.len() == 1 && run.guard.own_task_folder(&plain(&dir[0])) { return; } }
        for w in operands(args).iter().flatten() { run.writes(w); }
    } else if ["mv", "ln"].contains(&name) || LAST.contains(&name) {
        // A file moved out is taken away; a link to one is a way to write it.
        let (from, to) = copied(name, args);
        if !LAST.contains(&name) { for w in from.iter().flatten() { run.writes(w); } }
        // The copy kept of a file that is there (`cp -b`) is a file beside it.
        let kept = args.iter().take_while(|a| a[0] != "--").any(|a| a[0].starts_with("--backup") || (is_flag(&a[0]) && !a[0].starts_with("--") && a[0].contains('b')));
        for t in &to { into(run, t, &from, if kept { "~" } else { "" }); }
    } else if name == "dd" {
        for w in args.iter().flatten() { if let Some(f) = w.strip_prefix("of=") { run.writes(f); } }
    } else if EDITORS.contains(&name) {
        let (files, kept) = edited(name, args);
        for w in files.iter().flatten() {
            run.writes(w);
            for k in &kept { run.writes(&beside(w, k)); }
        }
    }
}
fn is_flag(w: &str) -> bool { w.len() > 1 && w.starts_with('-') }
/// The words that are no flags; after `--` all of them.
fn operands(args: &[Vec<String>]) -> Vec<Vec<String>> {
    let end = args.iter().position(|a| a[0] == "--").unwrap_or(args.len());
    args.iter().enumerate().filter(|(k, a)| *k > end || (*k < end && !is_flag(&a[0]))).map(|(_, a)| a.clone()).collect()
}
/// What is copied, and where to: the last word, or the folder of `-t`.
fn copied(name: &str, args: &[Vec<String>]) -> (Vec<Vec<String>>, Vec<String>) {
    let mut rest = args.to_vec();
    for k in 0..rest.len() {
        if let Some(d) = rest[k][0].strip_prefix("--target-directory=") { let d = d.to_string(); rest.remove(k); return (operands(&rest), vec![d]); }
        let flag = rest[k][0].as_str();
        let short = name != "rsync" && is_flag(flag) && !flag.starts_with("--") && flag.ends_with('t'); // rsync's `-t` is the times
        if (short || flag == "--target-directory") && k + 1 < rest.len() { let d = rest.remove(k + 1); rest.remove(k); return (operands(&rest), d); }
    }
    let mut from = operands(&rest);
    // One word with several values (`{a,b}`, a loop's `$f`) may be all of them.
    let to = from.pop().unwrap_or_default();
    (from, to)
}
/// Into a folder that is there, a file keeps its name; else the word is the file.
fn into(run: &mut Run, to: &str, from: &[Vec<String>], kept: &str) {
    let write = |run: &mut Run, f: &str| { run.writes(f); if !kept.is_empty() { run.writes(&beside(f, kept)); } };
    if !run.files(to).iter().any(|p| p.is_dir()) { return write(run, to); }
    let mut whole = from.is_empty();
    for f in from.iter().flatten() {
        let name = basename(f);
        // `cp -r x/. there` and `rsync x/ there` fill the folder itself.
        if f.ends_with('/') || matches!(name.as_str(), "" | "." | "..") { whole = true; } else { write(run, &format!("{}/{name}", to.trim_end_matches('/'))); }
    }
    if whole { run.writes(to); }
}
/// The copy kept of a file, by its ending: `.bak`, or a name with the file's own in it (`old_*`, `kept/*`).
fn beside(file: &str, ending: &str) -> String {
    if !ending.contains('*') { return format!("{file}{ending}"); }
    let name = ending.replace('*', &basename(file));
    match file.rsplit_once('/') { Some((dir, _)) if !name.contains('/') => format!("{dir}/{name}"), _ => name }
}
/// The files edited in place (those after the script, when a flag says in place), and the endings of the copies kept.
/// The flags are read letter by letter, as the programs read them (`-Ei.bak`, `-pie`).
fn edited(name: &str, args: &[Vec<String>]) -> (Vec<Vec<String>>, Vec<String>) {
    let perl = name == "perl";
    let (mut words, mut kept, mut apart, mut script, mut in_place, mut k) = (vec![], vec![], vec![], false, false, 0);
    while k < args.len() {
        let a = plain(&args[k][0]);
        k += 1;
        if a == "--" { words.extend_from_slice(&args[k..]); break; }
        if !is_flag(&a) { words.push(args[k - 1].clone()); continue; }
        if let Some(long) = a.strip_prefix("--") {
            let (flag, value) = long.split_once('=').map(|(f, v)| (f, Some(v))).unwrap_or((long, None));
            match flag {
                "in-place" => { in_place = true; kept.extend(value.map(str::to_string)); }
                "expression" | "file" => { script = true; if value.is_none() { k += 1; } }
                _ => {}
            }
            continue;
        }
        for (at, c) in a.char_indices().skip(1) {
            let rest = &a[at + c.len_utf8()..];
            match c {
                // What follows in the word is the ending of the copy it keeps.
                'i' | 'I' if !(perl && c == 'I') => {
                    in_place = true;
                    if !rest.is_empty() { kept.push(rest.to_string()); break; }
                    // BSD's sed takes the next word for it, which GNU's takes for the script or a file.
                    let Some(next) = args.get(k).map(|n| plain(&n[0])).filter(|_| !perl) else { break };
                    if next.is_empty() { k += 1; }
                    else if next.starts_with('.') && !next.contains('/') { kept.push(next); k += 1; }
                    else if is_flag(&next) { if name == "sed" && cfg!(target_os = "macos") { kept.push(next); } } // a Mac's `-i -e …` keeps `<file>-e`
                    else if !next.contains('/') { apart.push(next); }
                }
                'e' | 'f' => { script = true; if rest.is_empty() { k += 1; } break; }
                'E' if perl => { script = true; k += 1; break; }
                'M' | 'm' | 'I' if perl => break, // a module, a folder
                _ => {}
            }
        }
    }
    if !in_place { return (vec![], vec![]); }
    // It can be an ending only with a script and a file beside it.
    if words.len() >= if script { 2 } else { 3 } {
        kept.extend(apart.into_iter().filter(|n| cfg!(target_os = "macos") || n.chars().all(|c| c.is_alphanumeric() || "_~-".contains(c))));
    }
    if !script && !words.is_empty() { words.remove(0); }
    (words, kept)
}
