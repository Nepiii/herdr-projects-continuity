//! The guard against waiting in a shell: a Claude Code agent's Bash command that sleeps longer than 30 seconds, or a
//! loop that sleeps between its checks, is refused before it runs, with a message that says to end the turn instead:
//! the board wakes the agent when what it waits for happens. Run by the agent's PreToolUse hook (`wait-guard`, in the
//! launch settings of adapter.rs) on every Bash call, so it is light and never blocks a call it cannot read.
//! What counts: a `sleep` that is a command of its own (not a word in quotes, in `grep sleep`, in a commit message;
//! but one in a command substitution, quoted or not), its redirections left out,
//! the total of its durations (`sleep 1m 30s` is 90 seconds; `infinity` is forever); any `sleep` inside a `while`,
//! `until` or `for` loop, its condition included, whatever its length. A duration it cannot read (`sleep $n`) passes
//! outside a loop: only what is plainly a long wait is refused. The waits of one turn add up too (waited.rs).
use crate::json::*;

/// The longest sleep allowed outside a loop, in seconds.
pub const LONGEST: f64 = 30.0;
pub const MESSAGE: &str = "Do not wait or poll in the shell: end your turn instead. The board wakes you when what you wait for happens (news of a task, a message from the human with tell, a task you wait for done). A pause of 30 seconds or less, outside a loop, is allowed.";

/// Why this command is refused, or None when it may run.
pub fn refusal(cmd: &str) -> Option<String> {
    for (looped, args) in sleeps(cmd) {
        if looped { return Some(format!("Refused: a loop that sleeps between its checks is polling. {MESSAGE}")); }
        if let Some(secs) = seconds(&args) {
            if secs > LONGEST { return Some(format!("Refused: sleep {} is a wait of more than 30 seconds. {MESSAGE}", args.join(" "))); }
        }
    }
    None
}
/// The sleeps a command runs: is it in a loop, and its durations.
fn sleeps(cmd: &str) -> Vec<(bool, Vec<String>)> {
    let (mut out, mut depth) = (vec![], 0usize);
    for words in commands(cmd) {
        let mut i = 0;
        while i < words.len() {
            match words[i].as_str() {
                "while" | "until" | "for" => { depth += 1; i += 1; }
                "done" => { depth = depth.saturating_sub(1); i += 1; }
                "do" | "then" | "else" | "elif" | "if" | "!" | "{" | "}" | "time" | "nohup" | "exec" | "command" => i += 1,
                w if is_assignment(w) => i += 1,
                _ => break,
            }
        }
        // `for x in a b c`: the words after the name are the list, not a command.
        if words.first().map(|w| w == "for").unwrap_or(false) { continue; }
        let Some(head) = words.get(i) else { continue };
        if is_sleep(head) { out.push((depth > 0, words[i + 1..].to_vec())); }
    }
    out
}
pub(super) fn is_sleep(head: &str) -> bool { head.rsplit('/').next() == Some("sleep") }
pub(super) fn is_assignment(w: &str) -> bool { w.split_once('=').map(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit())).unwrap_or(false) }
/// The total of sleep's arguments in seconds; None when one of them cannot be read.
pub(super) fn seconds(args: &[String]) -> Option<f64> {
    let mut total = 0.0;
    for a in args {
        if a == "infinity" { return Some(f64::INFINITY); }
        let (n, unit) = match a.char_indices().last() { Some((k, c)) if c.is_ascii_alphabetic() => (&a[..k], c), _ => (a.as_str(), 's') };
        let n: f64 = n.parse().ok()?;
        total += n * match unit { 's' => 1.0, 'm' => 60.0, 'h' => 3600.0, 'd' => 86400.0, _ => return None };
    }
    Some(total)
}
/// A piece of a shell line: a command's words, with the pieces of each substitution in its double quotes; or what
/// stands between two commands (`&&`, `||`, `;`, a new line, `&`, `|`, `(`, `$(`, `)`, a backtick), or a redirection (`>`), before its command.
pub(super) enum Piece { Command(Vec<String>, Vec<Vec<Piece>>), Between(&'static str) }
/// The simple commands of a shell line, those of its substitutions among them.
fn commands(cmd: &str) -> Vec<Vec<String>> {
    fn flat(pieces: Vec<Piece>, out: &mut Vec<Vec<String>>) {
        for p in pieces { if let Piece::Command(words, inner) = p { for one in inner { flat(one, out); } out.push(words); } }
    }
    let mut out = vec![];
    flat(pieces(cmd), &mut out);
    out
}
/// A shell line in pieces, each command as its words: split at `; & | ( ) newline`, `$(` and backticks; quoted
/// text stays inside its word, but a command substitution inside double quotes (`"$(sleep 60)"`) is read as the
/// commands it runs. A redirection (`>/dev/null`, `2>&1`, `< in`) and its target are no words of the command; a comment
/// and the text of a here-document (`<<EOF` … `EOF`) are left out.
pub(super) fn pieces(cmd: &str) -> Vec<Piece> {
    fn cut(out: &mut Vec<Piece>, words: &mut Vec<String>, word: &mut String, quoted: &mut bool, inner: &mut Vec<Vec<Piece>>, end: bool) {
        if !word.is_empty() || *quoted { words.push(std::mem::take(word)); *quoted = false; }
        if end && !words.is_empty() { out.push(Piece::Command(std::mem::take(words), std::mem::take(inner))); }
    }
    /// Past the quoted text or the escaped character at `j` (a `'…'`, a `"…"`, a `\x`): where the next one starts.
    fn past(cs: &[char], j: usize) -> usize {
        match cs[j] {
            '\\' => j + 2,
            '\'' => { let mut k = j + 1; while k < cs.len() && cs[k] != '\'' { k += 1; } k + 1 }
            '"' => { let mut k = j + 1; while k < cs.len() && cs[k] != '"' { if cs[k] == '\\' { k += 1; } k += 1; } k + 1 }
            _ => j + 1,
        }
    }
    /// The text between `(` at `open` and its own `)`, and where that `)` is: a quoted or escaped `)` closes nothing.
    fn inside(cs: &[char], open: usize) -> (String, usize) {
        let (mut depth, mut j) = (0usize, open);
        while j < cs.len() {
            match cs[j] { '(' => depth += 1, ')' => { depth -= 1; if depth == 0 { break; } } '\\' | '\'' | '"' => { j = past(cs, j); continue; } _ => {} }
            j += 1;
        }
        (cs[(open + 1).min(cs.len())..j.min(cs.len())].iter().collect(), j)
    }
    let (mut out, mut words, mut word, mut quoted, mut inner) = (vec![], vec![], String::new(), false, vec![]);
    let mut docs: Vec<String> = vec![]; // here-documents whose text starts at the next line
    let cs: Vec<char> = cmd.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        match c {
            '\\' => { if let Some(n) = cs.get(i + 1) { if *n != '\n' { word.push(*n); } } i += 1; }
            '\'' => { quoted = true; i += 1; while i < cs.len() && cs[i] != c { word.push(cs[i]); i += 1; } }
            '"' => {
                quoted = true; i += 1;
                while i < cs.len() && cs[i] != '"' {
                    if cs[i] == '\\' { i += 1; if let Some(x) = cs.get(i) { word.push(*x); } i += 1; continue; }
                    if cs[i] == '$' && cs.get(i + 1) == Some(&'(') { let (text, end) = inside(&cs, i + 1); inner.push(pieces(&text)); i = end + 1; continue; }
                    if cs[i] == '`' { let mut j = i + 1; while j < cs.len() && cs[j] != '`' { j += 1; } inner.push(pieces(&cs[i + 1..j.min(cs.len())].iter().collect::<String>())); i = j + 1; continue; }
                    word.push(cs[i]); i += 1;
                }
            }
            '#' if word.is_empty() && !quoted => { while i < cs.len() && cs[i] != '\n' { i += 1; } continue; }
            ' ' | '\t' => cut(&mut out, &mut words, &mut word, &mut quoted, &mut inner, false),
            '<' if cs.get(i + 1) == Some(&'<') && cs.get(i + 2) != Some(&'<') => {
                i += 2;
                if cs.get(i) == Some(&'-') { i += 1; }
                while cs.get(i).is_some_and(|c| *c == ' ' || *c == '\t') { i += 1; }
                let mut d = String::new();
                while let Some(&x) = cs.get(i) { if x.is_whitespace() || ";&|()<>".contains(x) { break; } if !"'\"\\".contains(x) { d.push(x); } i += 1; }
                if !d.is_empty() { docs.push(d); out.push(Piece::Between(">")); }
                continue;
            }
            // A redirection: its file descriptor (`2>`), its operator and its target are left out.
            '>' | '<' => {
                if !quoted && !word.is_empty() && word.chars().all(|x| x.is_ascii_digit()) { word.clear(); } else { cut(&mut out, &mut words, &mut word, &mut quoted, &mut inner, false); }
                while cs.get(i).is_some_and(|x| "<>&|".contains(*x)) { i += 1; }
                while cs.get(i).is_some_and(|x| *x == ' ' || *x == '\t') { i += 1; }
                out.push(Piece::Between(">"));
                // Its target, quotes and escapes included (`>"my log.txt"`, `> my\ log`).
                while let Some(&x) = cs.get(i) { if x.is_whitespace() || ";&|()<>`".contains(x) { break; } i = past(&cs, i); }
                continue;
            }
            '\n' if !docs.is_empty() => {
                cut(&mut out, &mut words, &mut word, &mut quoted, &mut inner, true);
                out.push(Piece::Between("\n"));
                for d in std::mem::take(&mut docs) {
                    loop {
                        let start = i + 1;
                        let mut end = start; while end < cs.len() && cs[end] != '\n' { end += 1; }
                        i = end;
                        if start >= cs.len() || cs[start..end].iter().collect::<String>().trim() == d { break; }
                    }
                }
            }
            // `&>`, `&>>`: a redirection, read at its `>`; the command goes on.
            '&' if cs.get(i + 1) == Some(&'>') => cut(&mut out, &mut words, &mut word, &mut quoted, &mut inner, false),
            ';' | '&' | '|' | '(' | ')' | '\n' | '`' => {
                cut(&mut out, &mut words, &mut word, &mut quoted, &mut inner, true);
                let next = cs.get(i + 1);
                match c {
                    '&' if next == Some(&'&') => { out.push(Piece::Between("&&")); i += 1; }
                    '&' => out.push(Piece::Between("&")),
                    '\n' => out.push(Piece::Between("\n")),
                    '|' if next == Some(&'|') => { out.push(Piece::Between("||")); i += 1; }
                    '|' => { out.push(Piece::Between("|")); if next == Some(&'&') { i += 1; } }
                    '(' => out.push(Piece::Between("(")),
                    ')' => out.push(Piece::Between(")")),
                    '`' => out.push(Piece::Between("`")),
                    _ => out.push(Piece::Between(";")),
                }
            }
            '$' if cs.get(i + 1) == Some(&'(') => { cut(&mut out, &mut words, &mut word, &mut quoted, &mut inner, true); out.push(Piece::Between("$(")); i += 1; }
            _ => word.push(c),
        }
        i += 1;
    }
    cut(&mut out, &mut words, &mut word, &mut quoted, &mut inner, true);
    out
}
/// The hook itself, of this guard and of the one of the board's own folder (board_guard.rs): Claude Code's PreToolUse
/// input on stdin; a refusal is its structured deny on stdout. A command that passes, and the end of one (PostToolUse),
/// go to the measured wait of the turn (measured.rs), whose refusal is exit code 2. Anything it cannot read lets the
/// call through.
pub fn hook_main() -> i32 {
    use std::io::Read;
    let mut buf = String::new();
    let _ = std::io::stdin().take(4 << 20).read_to_string(&mut buf);
    let Ok(input) = serde_json::from_str::<Value>(&buf) else { return 0 };
    if input.s("hook_event_name").starts_with("PostToolUse") {
        super::measured::hook(&input, "");
        if let Some(said) = super::repeated::hook(&input) { println!("{said}"); } // the same failure a third time (repeated.rs)
        return 0;
    }
    let args: Vec<String> = std::env::args().skip(2).collect();
    if let Some(d) = decision(&input).or_else(|| super::board_guard::decision(&input, &super::board_guard::Guard::from_args(&args))) { println!("{d}"); return 0; }
    if let Some(why) = super::measured::hook(&input, args.windows(2).find(|w| w[0] == "--report").map_or("", |w| &w[1])) { eprintln!("{why}"); return 2; }
    0
}
/// The deny for this tool call, if it is refused.
pub fn decision(input: &Value) -> Option<Value> {
    if input.s("tool_name") != "Bash" { return None; }
    let cmd = input.at("tool_input").s("command");
    let why = refusal(cmd).or_else(|| super::waited::refusal(input, cmd))?;
    Some(json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": why } }))
}
