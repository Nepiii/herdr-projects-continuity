//! A shell line read into its words, redirections and here-documents, the commands inside `$(…)`, backticks, `<(…)` and
//! `>(…)` read the same way: what a quote, an escape or a `)` in them means is settled here, once.

/// A part of a word: quoted text (no pattern, no `~`, no `{a,b}` in it), bare text, a variable (its name and what
/// follows it in `${…}`), the commands of a substitution, or something this does not read.
#[derive(Clone, Debug)]
pub enum Piece { Quoted(String), Bare(String), Var(String, String), Sub(Vec<Tok>), Unread }
pub type Word = Vec<Piece>;
#[derive(Clone, Debug)]
pub enum Tok {
    Word(Word),
    /// A redirection that writes its target.
    Out(Word),
    /// What a here-document or a here-string gives the command, with the parts the shell expands in it.
    Text(Word),
    Pipe,
    /// `&&`, `||`: the next command of the same list.
    Next,
    /// `&`: the list before it ran in a shell of its own.
    Back,
    End,
    Open,
    Close,
}
pub fn lex(cmd: &str) -> Vec<Tok> {
    let mut l = Lexer { cs: cmd.chars().collect(), i: 0 };
    let mut out = vec![];
    // A `)` with no `(` ends nothing at the top.
    while l.i < l.cs.len() { out.extend(l.commands()); out.push(Tok::End); }
    out
}
/// Text the shell expands with no quotes around it (what follows `:-` in `${x:-…}`).
pub fn bare(text: &str) -> Word { Lexer { cs: text.chars().collect(), i: 0 }.word(true) }

struct Lexer { cs: Vec<char>, i: usize }
struct Doc { at: usize, end: String, tabs: bool, expands: bool }
impl Lexer {
    fn at(&self, k: usize) -> char { self.cs.get(self.i + k).copied().unwrap_or('\0') }
    fn blanks(&mut self) { while matches!(self.at(0), ' ' | '\t') || (self.at(0) == '\\' && self.at(1) == '\n') { self.i += if self.at(0) == '\\' { 2 } else { 1 }; } }
    /// The commands up to the `)` that closes them (taken too), or the end.
    fn commands(&mut self) -> Vec<Tok> {
        let mut out: Vec<Tok> = vec![];
        let mut open: Vec<char> = vec![]; // `(` a subshell, `c` a case, whose patterns end in `)`
        let mut docs: Vec<Doc> = vec![];
        while self.i < self.cs.len() {
            let (c, n) = (self.at(0), self.at(1));
            match c {
                ' ' | '\t' | '\r' => self.i += 1,
                '\\' if n == '\n' => self.i += 2,
                '#' => while self.i < self.cs.len() && self.at(0) != '\n' { self.i += 1; },
                '\n' => { self.i += 1; out.push(Tok::End); for d in std::mem::take(&mut docs) { out[d.at] = Tok::Text(self.doc(&d)); } }
                '&' if n == '>' => { self.i += 1; self.redirect(&mut out, &mut docs); }
                '&' | '|' if n == c => { self.i += 2; out.push(Tok::Next); }
                '|' => { self.i += if n == '&' { 2 } else { 1 }; out.push(Tok::Pipe); }
                '&' => { self.i += 1; out.push(Tok::Back); }
                ';' => { self.i += 1; out.push(Tok::End); }
                '(' => { self.i += 1; open.push('('); out.push(Tok::Open); }
                ')' => { self.i += 1; match open.last() { Some('(') => { open.pop(); out.push(Tok::Close); } Some(_) => out.push(Tok::End), None => return out } }
                '<' | '>' if n == '(' => { let w = self.word(false); out.push(Tok::Word(w)); }
                '<' | '>' => self.redirect(&mut out, &mut docs),
                _ => {
                    // The number of a redirection (`2>`) is no word.
                    let digits = self.cs[self.i..].iter().take_while(|x| x.is_ascii_digit()).count();
                    if digits > 0 && matches!(self.at(digits), '<' | '>') { self.i += digits; continue; }
                    let first = match out.last() { Some(Tok::Word(w)) => starts_a_command(w), _ => true };
                    let w = self.word(false);
                    match (first, w.as_slice()) {
                        (true, [Piece::Bare(b)]) if b == "case" => open.push('c'),
                        (true, [Piece::Bare(b)]) if b == "esac" => { if open.last() == Some(&'c') { open.pop(); } }
                        _ => {}
                    }
                    out.push(Tok::Word(w));
                }
            }
        }
        out
    }
    fn redirect(&mut self, out: &mut Vec<Tok>, docs: &mut Vec<Doc>) {
        let mut op = String::new();
        while op.len() < 3 && (matches!(self.at(0), '<' | '>') || (!op.is_empty() && matches!(self.at(0), '&' | '|' | '!')) || (op == "<<" && self.at(0) == '-')) {
            if !op.is_empty() && self.at(1) == '(' && matches!(self.at(0), '<' | '>') { break; } // `< <(…)`, written together
            op.push(self.at(0)); self.i += 1;
        }
        self.blanks();
        let w = self.word(false);
        match op.as_str() {
            "<<" | "<<-" => {
                let end = w.iter().map(|p| match p { Piece::Quoted(s) | Piece::Bare(s) => s.clone(), _ => String::new() }).collect();
                docs.push(Doc { at: out.len(), end, tabs: op == "<<-", expands: w.iter().all(|p| matches!(p, Piece::Bare(_))) });
                out.push(Tok::Text(vec![]));
            }
            "<<<" => out.push(Tok::Text(w)),
            // One that only reads: the commands of a `< <(…)` still run.
            "<" | "<&" => if w.iter().any(|p| matches!(p, Piece::Sub(_))) { out.push(Tok::Text(w)); },
            _ => {
                let fd = op.ends_with('&') && matches!(w.as_slice(), [Piece::Bare(b)] if b.chars().all(|c| c.is_ascii_digit() || c == '-'));
                if !fd { out.push(Tok::Out(w)); }
            }
        }
    }
    /// The text of a here-document, up to its end word.
    fn doc(&mut self, d: &Doc) -> Word {
        let mut text = String::new();
        while self.i < self.cs.len() {
            let mut line = String::new();
            while self.i < self.cs.len() && self.at(0) != '\n' { line.push(self.at(0)); self.i += 1; }
            self.i += 1;
            let l = if d.tabs { line.trim_start_matches('\t') } else { &line };
            if l == d.end { break; }
            text.push_str(l); text.push('\n');
        }
        if !d.expands { return vec![Piece::Quoted(text)]; }
        let mut inner = Lexer { cs: text.chars().collect(), i: 0 };
        let mut w = vec![];
        inner.quoted(&mut w, '\0');
        w
    }
    /// One word. `whole`: to the end of the text, blanks and all.
    fn word(&mut self, whole: bool) -> Word {
        let mut w: Word = vec![];
        while self.i < self.cs.len() {
            let c = self.at(0);
            match c {
                '<' | '>' if self.at(1) == '(' && w.is_empty() => { self.i += 2; let t = self.commands(); w.push(Piece::Sub(t)); }
                ' ' | '\t' | '\r' | '\n' | ';' | '&' | '|' | '(' | ')' | '<' | '>' if !whole => break,
                '\\' => { if self.at(1) != '\n' && self.i + 1 < self.cs.len() { let x = self.at(1); w.push(Piece::Quoted(x.to_string())); } self.i += 2; }
                '\'' => { self.i += 1; let mut s = String::new(); while self.i < self.cs.len() && self.at(0) != '\'' { s.push(self.at(0)); self.i += 1; } self.i += 1; w.push(Piece::Quoted(s)); }
                '"' => { self.i += 1; w.push(Piece::Quoted(String::new())); self.quoted(&mut w, '"'); }
                '$' if self.at(1) == '\'' => { self.i += 2; let s = self.ansi(); w.push(Piece::Quoted(s)); }
                '$' if self.at(1) == '"' => self.i += 1,
                '$' | '`' => self.expansion(&mut w),
                _ => { self.i += 1; match w.last_mut() { Some(Piece::Bare(b)) => b.push(c), _ => w.push(Piece::Bare(c.to_string())) } }
            }
        }
        w
    }
    /// Text in double quotes, up to `end` (taken too).
    fn quoted(&mut self, w: &mut Word, end: char) {
        let mut text = String::new();
        while self.i < self.cs.len() {
            let c = self.at(0);
            if c == end { self.i += 1; break; }
            match c {
                '\\' if matches!(self.at(1), '$' | '`' | '"' | '\\' | '\n') => { if self.at(1) != '\n' { text.push(self.at(1)); } self.i += 2; }
                '$' | '`' => { if !text.is_empty() { w.push(Piece::Quoted(std::mem::take(&mut text))); } self.expansion(w); }
                _ => { text.push(c); self.i += 1; }
            }
        }
        if !text.is_empty() { w.push(Piece::Quoted(text)); }
    }
    /// What a `$` or a backtick starts.
    fn expansion(&mut self, w: &mut Word) {
        if self.at(0) == '`' {
            self.i += 1;
            let mut s = String::new();
            while self.i < self.cs.len() && self.at(0) != '`' { if self.at(0) == '\\' && matches!(self.at(1), '`' | '\\' | '$') { self.i += 1; } s.push(self.at(0)); self.i += 1; }
            self.i += 1;
            return w.push(Piece::Sub(lex(&s)));
        }
        self.i += 1;
        let c = self.at(0);
        if c == '(' && self.at(1) == '(' { // arithmetic: no file is written in it
            let (mut depth, start) = (0, self.i);
            while self.i < self.cs.len() { match self.at(0) { '(' => depth += 1, ')' => { depth -= 1; if depth == 0 { break; } } _ => {} } self.i += 1; }
            if self.i > start && self.cs.get(self.i - 1) == Some(&')') { self.i += 1; return w.push(Piece::Unread); }
            self.i = start;
        }
        if c == '(' { self.i += 1; let t = self.commands(); return w.push(Piece::Sub(t)); }
        if c == '{' {
            self.i += 1;
            let (mut s, mut depth) = (String::new(), 1);
            while self.i < self.cs.len() { match self.at(0) { '{' => depth += 1, '}' => { depth -= 1; if depth == 0 { break; } } _ => {} } s.push(self.at(0)); self.i += 1; }
            self.i += 1;
            let n = s.chars().take_while(|x| x.is_ascii_alphanumeric() || *x == '_').count();
            return w.push(if n == 0 { Piece::Unread } else { Piece::Var(s[..n].into(), s[n..].into()) });
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let mut s = String::new();
            while self.at(0).is_ascii_alphanumeric() || self.at(0) == '_' { s.push(self.at(0)); self.i += 1; }
            return w.push(Piece::Var(s, String::new()));
        }
        if c.is_ascii_digit() || "@*#?$!-".contains(c) { self.i += 1; return w.push(Piece::Unread); }
        w.push(Piece::Quoted("$".into()));
    }
    /// `$'…'`, up to its closing quote.
    fn ansi(&mut self) -> String {
        let mut s = String::new();
        while self.i < self.cs.len() && self.at(0) != '\'' {
            if self.at(0) != '\\' { s.push(self.at(0)); self.i += 1; continue; }
            let c = self.at(1);
            self.i += 2;
            let base = match c { 'x' | 'u' | 'U' => 16, '0'..='7' => 8, _ => 0 };
            if base == 0 { s.push(match c { 'n' => '\n', 't' => '\t', 'r' => '\r', 'e' | 'E' => '\u{1b}', c => c }); continue; }
            if base == 8 { self.i -= 1; }
            let most = match c { 'x' => 2, 'u' => 4, 'U' => 8, _ => 3 };
            let digits: String = self.cs[self.i.min(self.cs.len())..].iter().take(most).take_while(|x| x.is_digit(base)).collect();
            self.i += digits.len();
            if let Some(x) = u32::from_str_radix(&digits, base).ok().and_then(char::from_u32) { s.push(x); }
        }
        self.i += 1;
        s
    }
}
/// After this word a command starts (`do`, `then` …).
fn starts_a_command(w: &Word) -> bool { matches!(w.as_slice(), [Piece::Bare(b)] if matches!(b.as_str(), "do" | "then" | "else" | "elif" | "if" | "while" | "until" | "!" | "{" | "time")) }
