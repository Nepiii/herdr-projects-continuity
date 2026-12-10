//! The way out of a turn past its cap of wait (measured.rs): the few commands that still run, read as Bash reads
//! them. The board's own program run to report, `git add`, `git commit`, git's reads (status, diff, log, show,
//! rev-parse), `cd`, and `tail` or `head` reading what a `|` hands them, chained by `&&`, `||`, `;`, a new line or
//! `|`. The line is read strictly: a backslash and a new line are taken out as Bash does, `'…'` is only text, a
//! here-document's text is skipped to its own end; a substitution, a subshell, the background, a redirection to a
//! file or from one, or anything not read for sure refuses the whole line.

/// Is this command line a way out of the turn? `board`: the board's own program, its full path.
pub fn is_way_out(cmd: &str, board: &str) -> bool {
    let Some(toks) = Lexer { cs: cmd.chars().collect(), i: 0, docs: vec![] }.run() else { return false };
    let (mut words, mut after_pipe, mut last, mut any) = (vec![], false, "", false);
    for t in toks.into_iter().chain([Tok::Op("\n")]) {
        match t {
            Tok::Word(w) => words.push(w),
            Tok::Op(op) => {
                if words.is_empty() {
                    // A blank line, or one after `|`, `&&` or `||` that goes on with it; never two operators.
                    if op == "\n" { continue; }
                    return false;
                }
                if !allowed(&words, board, after_pipe) { return false; }
                (any, after_pipe, last) = (true, op == "|", op);
                words.clear();
            }
        }
    }
    any && !["|", "&&", "||"].contains(&last)
}
fn allowed(words: &[String], board: &str, after_pipe: bool) -> bool {
    let w = |i: usize| words.get(i).map_or("", String::as_str);
    match w(0) {
        x if !board.is_empty() && x == board => w(1) == "report",
        "git" => ["add", "commit", "status", "diff", "log", "show", "rev-parse"].contains(&w(1)),
        "cd" => true,
        "tail" | "head" => after_pipe && filter_args(&words[1..]),
        _ => false,
    }
}
/// The words of `tail` or `head` as a filter of what it is handed, from a closed list: a count (`-n 5`, `-n5`,
/// `--lines=5`, `-c +2`, `-5`), `-q`, `-v`, `-z` in full, and `-`, its standard input. Anything else may be a file to
/// read or follow (`123`, `-- 123`, `+5`), or a long option cut short (`--fol` is `--follow`).
fn filter_args(args: &[String]) -> bool {
    let digits = |d: &str| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit());
    let count = |n: &str| digits(n.strip_prefix(['+', '-']).unwrap_or(n));
    let mut wants_count = false;
    for a in args.iter().map(String::as_str) {
        let ok = if wants_count { wants_count = false; count(a) } else {
            match a {
                "-n" | "-c" | "--lines" | "--bytes" => { wants_count = true; true }
                "-" | "-q" | "-v" | "-z" | "--quiet" | "--silent" | "--verbose" | "--zero-terminated" => true,
                _ => ["-n", "-c", "--lines=", "--bytes="].iter().any(|p| a.strip_prefix(p).is_some_and(count)) || a.strip_prefix('-').is_some_and(digits),
            }
        };
        if !ok { return false; }
    }
    !wants_count
}

enum Tok { Word(String), Op(&'static str) }
/// A here-document still to read: its delimiter, whether it was quoted (its text is then only text), and `<<-`.
struct Doc { end: String, quoted: bool, tabs: bool }
struct Lexer { cs: Vec<char>, i: usize, docs: Vec<Doc> }
impl Lexer {
    /// Past a backslash and a new line, which Bash takes out of the line outside `'…'` and here-documents.
    fn cur(&mut self) -> Option<char> {
        while self.cs.get(self.i) == Some(&'\\') && self.cs.get(self.i + 1) == Some(&'\n') { self.i += 2; }
        self.cs.get(self.i).copied()
    }
    fn bump(&mut self) -> Option<char> { let c = self.cur(); self.i += 1; c }
    fn next_is(&mut self, c: char) -> bool { if self.cur() == Some(c) { self.i += 1; true } else { false } }
    /// The line in tokens; None when it holds anything this does not read for sure.
    fn run(mut self) -> Option<Vec<Tok>> {
        let mut out = vec![];
        loop {
            while matches!(self.cur(), Some(' ' | '\t')) { self.i += 1; }
            let Some(c) = self.cur() else { break };
            match c {
                '\n' => { self.i += 1; out.push(Tok::Op("\n")); self.bodies()?; }
                '#' => { while self.cs.get(self.i).is_some_and(|c| *c != '\n') { self.i += 1; } }
                ';' => { self.i += 1; if self.cur() == Some(';') { return None; } out.push(Tok::Op(";")); }
                '&' => { self.i += 1; if self.next_is('&') { out.push(Tok::Op("&&")); } else if self.next_is('>') { self.next_is('>'); self.target()?; } else { return None; } }
                '|' => { self.i += 1; if self.next_is('|') { out.push(Tok::Op("||")); } else if self.cur() == Some('&') { return None; } else { out.push(Tok::Op("|")); } }
                '(' | ')' => return None,
                '<' | '>' => self.redirect()?,
                _ => {
                    // A file descriptor before a redirection (`2>`), else a word.
                    let at = self.i;
                    while self.cur().is_some_and(|c| c.is_ascii_digit()) { self.i += 1; }
                    if self.i > at && matches!(self.cur(), Some('<' | '>')) { self.redirect()?; } else { self.i = at; out.push(Tok::Word(self.word()?)); }
                }
            }
        }
        self.docs.is_empty().then_some(out)
    }
    /// A word, quotes taken out; None for a substitution, a variable or a quote left open.
    fn word(&mut self) -> Option<String> {
        let mut w = String::new();
        while let Some(c) = self.cur() {
            match c {
                ' ' | '\t' | '\n' | ';' | '&' | '|' | '(' | ')' | '<' | '>' => break,
                '\'' => { self.i += 1; loop { let c = *self.cs.get(self.i)?; self.i += 1; if c == '\'' { break; } w.push(c); } }
                '"' => {
                    self.i += 1;
                    loop {
                        match self.bump()? {
                            '"' => break,
                            '$' | '`' => return None,
                            '\\' => { let n = *self.cs.get(self.i)?; self.i += 1; if !"$`\"\\".contains(n) { w.push('\\'); } w.push(n); }
                            x => w.push(x),
                        }
                    }
                }
                '\\' => { self.i += 1; w.push(*self.cs.get(self.i)?); self.i += 1; }
                '$' | '`' => return None,
                x => { w.push(x); self.i += 1; }
            }
        }
        Some(w)
    }
    /// A redirection, at its `<` or `>`: only to `/dev/null` or to another descriptor (`2>&1`), or a here-document.
    fn redirect(&mut self) -> Option<()> {
        if self.next_is('>') {
            if self.cur() == Some('|') { return None; }
            self.next_is('>');
            if self.next_is('&') { let at = self.i; while self.cur().is_some_and(|c| c.is_ascii_digit() || c == '-') { self.i += 1; } return (self.i > at && !self.cur().is_some_and(|c| !" \t\n;&|".contains(c))).then_some(()); }
            return self.target();
        }
        self.i += 1; // `<`
        if !self.next_is('<') || self.cur() == Some('<') { return None; } // a file read, or `<<<`
        let tabs = self.next_is('-');
        while matches!(self.cur(), Some(' ' | '\t')) { self.i += 1; }
        let q = self.cur().filter(|c| *c == '\'' || *c == '"');
        if q.is_some() { self.i += 1; }
        let mut end = String::new();
        while let Some(c) = self.cs.get(self.i).copied().filter(|c| c.is_ascii_alphanumeric() || *c == '_') { end.push(c); self.i += 1; }
        if let Some(q) = q { if self.cs.get(self.i) != Some(&q) { return None; } self.i += 1; }
        if end.is_empty() || self.cur().is_some_and(|c| !" \t\n;&|<>".contains(c)) { return None; }
        self.docs.push(Doc { end, quoted: q.is_some(), tabs });
        Some(())
    }
    /// The target of `>`, `>>` or `&>`: `/dev/null` only, a file may be one that waits (a named pipe).
    fn target(&mut self) -> Option<()> {
        while matches!(self.cur(), Some(' ' | '\t')) { self.i += 1; }
        (self.word()? == "/dev/null").then_some(())
    }
    /// The text of the here-documents of the line just ended, each to its own last line; an unquoted one may hold no
    /// `$`, backtick or backslash, which Bash would read.
    fn bodies(&mut self) -> Option<()> {
        for d in std::mem::take(&mut self.docs) {
            loop {
                if self.i >= self.cs.len() { return None; }
                let start = self.i;
                while self.cs.get(self.i).is_some_and(|c| *c != '\n') { self.i += 1; }
                let line: String = self.cs[start..self.i].iter().collect();
                self.i = (self.i + 1).min(self.cs.len());
                if (if d.tabs { line.trim_start_matches('\t') } else { &line }) == d.end { break; }
                if !d.quoted && line.contains(['$', '`', '\\']) { return None; }
            }
        }
        Some(())
    }
}
