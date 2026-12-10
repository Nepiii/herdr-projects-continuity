//! How long a shell command may wait: its sleeps, for the total of a turn (waited.rs). The guard reads the command
//! before it runs, so what an ordinary command answers is not known: a sleep that may run counts (`cd x && sleep 20`,
//! `test -d x || sleep 20`), the longest way through an `if` or a `case`, a function's body at each call. A sleep the
//! shell surely skips does not: after `true ||` or `false &&`, in the branch of an `if false`, after an `exit` that
//! surely runs.
use super::wait_guard::{is_assignment, is_sleep, pieces, seconds, Piece};
use std::collections::HashMap;

/// Does a shell take this command at all (an open quote, an `if` with no `fi`)? It reads it and runs nothing of it.
/// Where Bash refuses, zsh is asked: the agent's shell may be that one, and a Mac's Bash 3.2 does not know `&>>`.
/// Where there is no bash to ask, it is taken as read.
pub fn readable(cmd: &str) -> bool {
    use std::process::{Command, Stdio};
    let takes = |shell: &str, args: &[&str]| Command::new(shell).args(args).arg(cmd).env_remove("BASH_ENV").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success());
    takes("bash", &["-n", "-c"]).unwrap_or(true) || takes("zsh", &["-f", "-n", "-c"]).unwrap_or(false)
}
/// The seconds it may wait in all: a duration it cannot read, or one that takes time off, counts for nothing.
pub fn waits(cmd: &str) -> f64 {
    let mut r = Reader { levels: vec![Level::default()], functions: HashMap::new() };
    let all = pieces(cmd);
    // Twice: a function may call one that is written after it.
    for _ in 0..2 {
        r.levels = vec![Level::default()];
        r.walk(&all);
        while r.levels.len() > 1 { r.close(); }
    }
    r.top().seconds()
}
/// A part of the line with an end of its own: the line itself, a `( )`, a `{ }`, an `if`, a `case`, a loop.
#[derive(Default)]
struct Level {
    open: &'static str,
    /// What it waits so far; what the branches before this one wait at most; what all branches have before them.
    sum: f64, best: f64, shared: f64,
    /// Is the rest skipped: by the `&&` or `||` before it, or (`never`) for good or to the end of its branch?
    skip: bool, never: bool,
    /// The branch that surely runs is here or past, and the rest of the `if` does not run; one that may run came before.
    taken: bool, unsure: bool,
    /// How it ended so far, where that is known: the last command's answer.
    ok: Option<bool>,
    /// Joined by `&&` (true) or `||` (false) to a command whose answer is not known.
    joined: Option<bool>,
    piped: bool,
    /// A redirection, which may fail: what the command answers is not known.
    redirected: bool,
    /// A `( )` has just ended.
    closed: bool,
    /// An `exit` that surely runs was the last command (in a pipe or behind a `&` it ends nothing), or came before.
    stop: bool, ended: bool,
    /// `never` and `ended` as they were before this list: an `&` at its end puts all of it aside.
    before: (bool, bool),
    /// What the last command added: nothing after all, where a `()` makes it a function's name.
    called: f64,
    /// A group after `!`, and one of a `coproc`, which runs aside.
    not: bool, aside: bool,
    /// Nothing yet after `&&`, `||` or `|`: a new line ends nothing there. A command's own words have begun. Anything at all.
    open_end: bool, begun: bool, used: bool,
    /// In a `case`: in a pattern, after one `;`, after a `;&` (the next branch runs too).
    pattern: bool, semi: bool, falls: bool,
    /// The last command's name, a function that has its body next, and the function this is the body of.
    last: String, next: Option<String>, body: Option<String>,
}
impl Level {
    fn seconds(&self) -> f64 { self.sum.max(self.best) }
    /// Another branch: what the last one waited is kept, and it starts from what all have before them.
    fn branch(&mut self) { self.best = self.seconds(); self.sum = self.shared; }
    fn answered(&mut self, ok: Option<bool>) {
        if self.skip || self.never { return; }
        self.ok = match self.joined { _ if self.piped => None, Some(and) if ok != Some(!and) => None, _ => ok };
    }
    /// Does what runs here surely run, when the level around it does?
    fn sure(&self) -> bool { match self.open { "if" => self.taken && !self.unsure, "case" | "loop" => false, _ => true } }
}
struct Reader { levels: Vec<Level>, functions: HashMap<String, f64> }
impl Reader {
    fn top(&mut self) -> &mut Level { let n = self.levels.len() - 1; &mut self.levels[n] }
    fn runs(&self) -> bool { self.levels.iter().all(|l| !l.skip && !l.never) }
    fn open(&mut self, open: &'static str) {
        let body = self.top().next.take();
        { let t = self.top(); t.open_end = false; t.used = true; }
        self.levels.push(Level { open, body, ..Default::default() });
    }
    /// Ends the last level: its wait is its parent's, or its function's.
    fn close(&mut self) {
        if self.levels.len() < 2 { return; }
        let Some(l) = self.levels.pop() else { return };
        // A `( )` may end on an error before its last command (`${x:?}`): that it succeeds is never sure.
        let (secs, ok) = (l.seconds(), match l.open { _ if l.aside => None, "{" => l.ok.map(|ok| ok != l.not), "(" => l.ok.filter(|ok| !ok), _ => None });
        // As far out as it surely runs, and no further than its subshell or its function.
        let stop = matches!(l.open, "{" | "if") && l.body.is_none() && !l.aside && (l.ended || l.stop && l.sure());
        match l.body { // Which of two bodies it has is not sure: the longest.
            Some(f) => { let had = self.functions.get(&f).copied().unwrap_or(0.0); self.functions.insert(f, secs.max(had)); self.top().answered(None); }
            None => { let t = self.top(); t.sum += secs; t.answered(ok); t.stop = stop && t.joined.is_none() && !t.piped; } }
        let t = self.top();
        t.begun = true;
        t.closed = true;
    }
    fn close_if(&mut self, open: &str) { if self.top().open == open { self.close(); } }
    fn walk(&mut self, all: &[Piece]) {
        for p in all { match p { Piece::Between(b) => self.between(b), Piece::Command(words, inner) => self.command(words, inner) } }
    }
    fn between(&mut self, b: &str) {
        let t = self.top();
        // After a `( )`, with no word of its own: it may not have run.
        if b == ">" { if t.closed { t.answered(None); t.stop = false; } else { t.answered(None); t.redirected = true; } t.used = true; t.open_end = false; return; }
        t.closed = false;
        match b {
            "|" | "&" => t.stop = false,
            "&&" | "||" | ";" | "\n" => if std::mem::take(&mut t.stop) { t.never = true; t.ended |= t.sure(); },
            _ => {}
        }
        match b {
            "&" => { (t.never, t.ended) = t.before; t.skip = false; t.ok = None; }
            ";" | "\n" if !t.open_end => t.before = (t.never, t.ended),
            _ => {}
        }
        let semi = std::mem::replace(&mut t.semi, b == ";");
        match b {
            "(" if t.open == "case" && t.pattern => {}
            "(" => { let sub = t.begun; self.open(if sub { "w(" } else { "(" }); }
            "$(" => { t.used = true; self.open("$("); }
            ")" if t.open == "case" => { t.pattern = false; if !std::mem::take(&mut t.falls) { t.branch(); } t.never = false; t.before = (false, t.ended); t.skip = false; t.joined = None; t.begun = false; }
            ")" => {
                // `f()`: what comes next is the body of a function.
                let body = matches!(t.open, "(" | "w(") && !t.used;
                let named = t.open == "w(";
                if matches!(t.open, "(" | "w(" | "$(") { self.close(); }
                if body { let t = self.top(); if !t.last.is_empty() { t.next = Some(t.last.clone()); t.begun = false; if named { t.sum -= t.called; } } }
            }
            "`" => if t.open == "`" { self.close() } else { self.open("`") },
            "&&" | "||" => {
                let and = b == "&&";
                t.joined = if t.ok.is_none() { Some(and) } else { None };
                t.skip = t.ok == Some(!and);
                t.open_end = true; t.begun = false; t.piped = false;
            }
            "|" => { t.piped = true; t.open_end = true; t.begun = false; }
            "\n" if t.open_end => {}
            _ => {
                if b == ";" && semi && t.open == "case" { t.pattern = true; }
                if b == "&" && semi { t.falls = true; t.pattern = true; }
                t.skip = false; t.joined = None; t.piped = false; t.open_end = false; t.begun = false;
                if b != "\n" { t.next = None; }
            }
        }
    }
    /// The words before a command's own name, and how many they are: an `if`, a `{`, a `!`, an assignment.
    fn lead(&mut self, words: &[String]) -> (usize, bool, bool) {
        let (mut not, mut exec, mut aside, mut i) = (false, false, false, 0);
        while let Some(w) = words.get(i) {
            let levels = self.levels.len();
            match w.as_str() {
                "{" => self.open("{"),
                "}" => self.close_if("{"),
                "if" => self.open("if"),
                "then" => {
                    let t = self.top();
                    t.shared = t.sum;
                    t.never = t.taken || t.ok == Some(false);
                    t.before = (t.never, t.ended);
                    t.taken |= t.ok == Some(true);
                    t.unsure |= t.ok.is_none() && !t.never;
                }
                "else" | "elif" => { let t = self.top(); t.branch(); t.never = t.taken; t.before = (t.never, t.ended); t.taken |= w == "else"; t.ok = None; }
                "fi" => self.close_if("if"),
                "case" => { self.open("case"); self.top().pattern = true; return (words.len(), false, false); }
                "esac" => self.close_if("case"),
                "while" | "until" | "for" | "select" => self.open("loop"),
                "done" => self.close_if("loop"),
                "function" => {
                    let name = words.get(i + 1).cloned().unwrap_or_default();
                    let t = self.top();
                    t.last = name.clone();
                    t.next = Some(name);
                    if words.get(i + 2).is_some_and(|w| w == "{") { self.open("{"); i += 2; } else { return (words.len(), false, false); }
                }
                "!" => { not = !not; self.top().begun = true; }
                "exec" => exec = true,
                "coproc" => { aside = true; if words.get(i + 2).is_some_and(|w| w == "{") { i += 1; } }
                "do" | "time" | "nohup" | "command" => {}
                w if is_assignment(w) => self.top().begun = true,
                _ => break,
            }
            // What stands before a group is the group's, not its first command's.
            if self.levels.len() > levels { let t = self.top(); (t.not, t.aside) = (std::mem::take(&mut not), std::mem::take(&mut aside)); }
            i += 1;
        }
        (i, not, exec)
    }
    fn command(&mut self, words: &[String], inner: &[Vec<Piece>]) {
        let t = self.top();
        t.semi = false;
        t.closed = false;
        let redirected = std::mem::take(&mut t.redirected);
        if t.open == "case" && t.pattern && words.first().is_none_or(|w| w != "esac") { return; }
        t.open_end = false;
        t.used = true;
        let (i, not, exec) = self.lead(words);
        // Each runs in a shell of its own: how one ends is nothing to the next.
        for one in inner {
            let n = self.levels.len();
            self.open("$(");
            self.walk(one);
            while self.levels.len() > n { self.close(); }
        }
        let Some(head) = words.get(i) else {
            let t = self.top();
            if words[0] != "function" { t.last.clear(); }
            if words.last().is_some_and(|w| w == "!") { t.answered(None); }
            if redirected { t.answered(None); t.stop = false; }
            if i > 0 && words.last().is_some_and(|w| is_assignment(w)) { t.answered(None); }
            return;
        };
        let secs = if is_sleep(head) { seconds(&words[i + 1..]).filter(|s| *s >= 0.0) } else { None };
        let more = secs.or_else(|| self.functions.get(head.as_str()).copied()).unwrap_or(0.0);
        let (rest, known) = (&words[i + 1..], !self.functions.contains_key(head.as_str()));
        let runs = self.runs();
        let t = self.top();
        t.begun = true;
        t.last = head.clone();
        t.called = if runs { more } else { 0.0 };
        t.sum += t.called;
        // Sure only of a plain command: with a redirection, an assignment or a word to expand, it may fail before it runs.
        let plain = known && !redirected && words[..i].iter().all(|w| w != "coproc") && inner.is_empty() && !words[..i].iter().any(|w| is_assignment(w));
        let ok = match head.as_str() { "false" if known => Some(false), _ if !plain => None, "true" | ":" if rest.is_empty() => Some(true), _ if secs.is_some() && !rest.is_empty() => Some(true), _ => None };
        t.answered(ok.map(|ok| ok != not));
        let ends = exec || head == "exit" && rest.len() < 2;
        if runs && ends { let t = self.top(); t.stop = plain && t.joined.is_none() && !t.piped; }
    }
}
