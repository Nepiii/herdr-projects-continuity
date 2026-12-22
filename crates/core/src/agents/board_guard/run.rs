//! Which file in the board's folder a shell line would write: its commands are followed in order, with the folder they
//! run in (`cd`), the variables they set, the words they make (`~`, `{a,b}`, `$x`, `$(…)`) and the commands they run in
//! turn (`bash -c`, `xargs`, `find -exec`). What cannot be known before it runs (`$(some program)`) is not guessed.
use super::lex::{bare, lex, Piece, Tok, Word};
use super::{writers, Guard};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Stands in a word for what cannot be read.
const UNREAD: char = '\u{E010}';
/// The characters a quote takes the meaning from, and what stands for each while a word is made.
const MEANT: &str = "{,}~*?[";
pub(super) fn hide(s: &str) -> String { s.chars().map(|c| MEANT.chars().position(|m| m == c).and_then(|k| char::from_u32(0xE000 + k as u32)).unwrap_or(c)).collect() }
/// The word as it is.
pub fn plain(s: &str) -> String { s.chars().map(|c| (c as u32).checked_sub(0xE000).and_then(|k| MEANT.chars().nth(k as usize)).unwrap_or(c)).collect() }
/// Never more values for a word than this, nor programs inside programs.
const MOST: usize = 200;
pub const DEEPEST: u32 = 12;

pub fn first_forbidden(cmd: &str, cwd: Option<PathBuf>, guard: &Guard, env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let mut r = Run { guard, env, vars: HashMap::new(), old: cwd.clone(), cwd, depth: 0, hit: None, zsh: env("SHELL").is_some_and(|s| s.ends_with("zsh")), shown: false };
    r.all(&lex(cmd), vec![]);
    r.hit
}
/// One command, each of its words with every value it may have.
#[derive(Default)]
struct Cmd { words: Vec<Vec<String>>, outs: Vec<String>, texts: Vec<String> }
pub struct Run<'a> {
    pub(super) guard: &'a Guard,
    env: &'a dyn Fn(&str) -> Option<String>,
    pub(super) vars: HashMap<String, Vec<String>>,
    pub(super) cwd: Option<PathBuf>,
    old: Option<PathBuf>,
    pub(super) depth: u32,
    pub(super) hit: Option<PathBuf>,
    /// The shell that reads these commands is zsh.
    pub(super) zsh: bool,
    /// No `apply_patch` runs here, whatever the words say.
    pub(super) shown: bool,
}
/// Where a shell is: its folder, the one before, its variables.
type Place = (Option<PathBuf>, Option<PathBuf>, HashMap<String, Vec<String>>);
/// Commands that go together (the whole line, a loop, `{ … }`, `( … )`): where the shell was when the list (`a && b`)
/// and the pipeline under way in it began.
struct Block { list: Place, command: Place, piped: bool, after_pipe: bool, subshell: bool }
impl Block { fn at(r: &Run, subshell: bool) -> Block { Block { list: r.place(), command: r.place(), piped: false, after_pipe: false, subshell } } }
/// What stands before a command, and what begins and ends several of them.
fn leads(w: &str) -> bool { matches!(w, "do" | "then" | "else" | "elif" | "if" | "while" | "until" | "!" | "{" | "}" | "time") }
fn opens(w: &str) -> bool { matches!(w, "while" | "until" | "for" | "select" | "if" | "case" | "{") }
fn closes(w: &str) -> bool { matches!(w, "done" | "fi" | "esac" | "}") }
impl Run<'_> {
    /// The commands in order; what the last of them prints, as far as it is known: paths and words. `given`: what is
    /// piped into the first.
    pub fn all(&mut self, toks: &[Tok], given: Vec<String>) -> Vec<String> {
        if self.depth >= DEEPEST { return vec![]; }
        self.depth += 1;
        let (mut c, mut given, mut said) = (Cmd::default(), given, vec![]);
        let mut open = vec![Block::at(self, false)];
        for t in toks.iter().chain([&Tok::End]) {
            match t {
                Tok::Word(w) => {
                    let first = c.words.iter().all(|v| leads(&v[0]));
                    if let ([Piece::Bare(b)], true) = (w.as_slice(), first) {
                        if opens(b) { open.push(Block::at(self, false)); } else if closes(b) && open.len() > 1 { open.pop(); }
                    }
                    let v = self.values(w); c.words.push(v);
                }
                Tok::Out(w) => c.outs.extend(self.values(w)),
                Tok::Text(w) => c.texts.extend(self.values(w)),
                _ => {
                    let empty = c.words.is_empty() && c.outs.is_empty() && c.texts.is_empty();
                    // Only the last command of a pipeline may run in this shell: in zsh it does, in Bash it does not.
                    let block = open.last_mut().unwrap();
                    if matches!(t, Tok::End) && empty && block.after_pipe { continue; } // the line goes on after a `|`
                    if !empty { said = self.command(std::mem::take(&mut c), std::mem::take(&mut given)); }
                    let block = open.last_mut().unwrap();
                    block.after_pipe = matches!(t, Tok::Pipe);
                    match t {
                        Tok::Pipe => { self.back_to(block.command.clone()); block.piped = true; given = said.clone(); }
                        Tok::Open => open.push(Block::at(self, true)),
                        Tok::Close => if open.len() > 1 { let b = open.pop().unwrap(); if b.subshell { self.back_to(b.list); } },
                        _ => {
                            if block.piped && !self.zsh { self.back_to(block.command.clone()); }
                            if matches!(t, Tok::Back) { self.back_to(block.list.clone()); }
                            block.piped = false;
                            block.command = self.place();
                            if !matches!(t, Tok::Next) { block.list = self.place(); }
                        }
                    }
                }
            }
        }
        self.depth -= 1;
        said
    }
    pub(super) fn place(&self) -> Place { (self.cwd.clone(), self.old.clone(), self.vars.clone()) }
    pub(super) fn back_to(&mut self, p: Place) { (self.cwd, self.old, self.vars) = p; }
    /// The same in a shell of its own: what it sets and where it goes stays in it.
    pub(super) fn aside(&mut self, toks: &[Tok], given: Vec<String>) -> Vec<String> {
        let was = self.place();
        let said = self.all(toks, given);
        self.back_to(was);
        said
    }
    fn var(&self, name: &str) -> Vec<String> {
        if let Some(v) = self.vars.get(name) { return v.clone(); }
        if name == "PWD" { return vec![self.cwd.as_ref().map(|p| hide(&p.display().to_string())).unwrap_or(UNREAD.into())]; }
        match (self.env)(name) { Some(v) => vec![hide(&v)], None => vec![UNREAD.into(), String::new()] }
    }
    /// Every value a word may have.
    fn values(&mut self, w: &Word) -> Vec<String> {
        let mut all = vec![String::new()];
        for p in w {
            let part: Vec<String> = match p {
                Piece::Quoted(s) => vec![hide(s)],
                Piece::Bare(s) => vec![s.clone()],
                Piece::Unread => vec![UNREAD.into()],
                Piece::Sub(t) => { let v = self.aside(t, vec![]); if v.is_empty() { vec![UNREAD.into()] } else { v } }
                Piece::Var(n, op) => {
                    let mut v = self.var(n);
                    if let Some(rest) = [":-", ":=", "-", "="].iter().find_map(|o| op.strip_prefix(o)) {
                        if v.iter().any(|x| x.is_empty() || x.starts_with(UNREAD)) { v = self.values(&bare(rest)); }
                    } else if op == "%/*" { v = v.iter().map(|x| dirname(x)).collect(); }
                    else if op == "##*/" { v = v.iter().map(|x| basename(x)).collect(); }
                    v
                }
            };
            all = all.iter().flat_map(|a| part.iter().map(move |b| format!("{a}{b}"))).take(MOST).collect();
        }
        all.iter().flat_map(|s| braces(s)).map(|s| self.tilde(&s)).take(MOST).collect()
    }
    fn tilde(&self, s: &str) -> String {
        let Some(rest) = s.strip_prefix('~') else { return s.into() };
        let end = rest.find('/').unwrap_or(rest.len());
        let home = || self.var("HOME").remove(0);
        match &rest[..end] {
            "" => format!("{}{rest}", home()),
            "+" => format!("{}{}", self.var("PWD").remove(0), &rest[1..]),
            u if self.var("USER").iter().any(|x| x == u) => format!("{}{}", home(), &rest[end..]),
            _ => s.into(),
        }
    }
    /// A word as a path: None when it cannot be told where it is.
    pub fn path(&self, word: &str) -> Option<PathBuf> {
        if word.is_empty() || word.starts_with(UNREAD) { return None; }
        let p = PathBuf::from(self.tilde(word));
        if p.is_absolute() { Some(p) } else { self.cwd.as_ref().map(|c| PathBuf::from(hide(&c.display().to_string())).join(p)) }
    }
    pub fn files(&self, word: &str) -> Vec<PathBuf> {
        let Some(p) = self.path(word) else { return vec![] };
        // A pattern is one only in its bare characters: a folder's own `[` (its name was not typed) is hidden.
        self.guard.places.glob(&p, &|s| s.contains(['*', '?', '['])).iter().map(|p| PathBuf::from(plain(&p.display().to_string()))).collect()
    }
    /// This word names a file that is written.
    pub fn writes(&mut self, word: &str) {
        for p in self.files(word) { if self.hit.is_none() && self.guard.forbidden(&p) { self.hit = Some(p); } }
    }
    /// This word names a file that is taken away.
    pub fn takes(&mut self, word: &str) {
        for p in self.files(word) { if self.hit.is_none() && self.guard.kept(&p) { self.hit = Some(p); } }
    }
    pub fn folder(&self, p: &Path) -> bool { self.guard.places.folder(p) }
    /// The far mount (mounts.rs) this word goes through, but for one that comes back to the board's folder.
    pub fn far(&self, word: &str) -> Option<usize> { self.files(word).iter().map(|p| self.guard.places.real(p)).filter(|r| !self.guard.holds(&r.path)).find_map(|r| r.through) }
    /// This word names files that are read or linked to: refused as a write is, but for those on a far mount (returned).
    pub fn names(&mut self, word: &str) -> Option<usize> {
        let far = self.far(word);
        for p in self.files(word) { let r = self.guard.places.real(&p); if self.hit.is_none() && (r.through.is_none() || self.guard.holds(&r.path)) && self.guard.forbidden(&p) { self.hit = Some(p); } }
        far
    }
    /// The command makes this name a way to what is on far mount `k`.
    pub fn leads_far(&self, word: &str, k: usize) {
        let Some(p) = self.path(word) else { return };
        let (Some(dir), Some(name)) = (p.parent(), p.file_name()) else { return };
        for d in self.files(&dir.display().to_string()) { self.guard.places.leads_far(&d, &name.to_string_lossy(), k); }
    }
    /// The words that name something in the board's folder.
    fn inside(&self, words: &[String]) -> Vec<String> { words.iter().filter(|w| self.files(w).iter().any(|p| self.guard.may_hold(p))).cloned().collect() }
    /// One command: what it writes, what it sets, and what it prints as far as that is known.
    fn command(&mut self, c: Cmd, given: Vec<String>) -> Vec<String> {
        for o in &c.outs { self.writes(o); }
        let mut words = c.words;
        // What stands before the command itself.
        while let Some(w) = words.first() {
            let w = w[0].clone();
            if leads(&w) || matches!(w.as_str(), "export" | "local" | "declare" | "typeset" | "readonly") { words.remove(0); continue; }
            let Some((name, _)) = assignment(&w) else { break };
            let (name, n) = (name.to_string(), name.len() + 1);
            let v = words.remove(0).iter().map(|x| self.tilde(x.get(n..).unwrap_or(""))).collect();
            self.vars.insert(name, v);
        }
        if words.is_empty() { return vec![]; }
        self.named(words, given, c.texts)
    }
    /// A command by its name, with what is piped into it and the text of its here-documents.
    pub fn named(&mut self, mut words: Vec<Vec<String>>, given: Vec<String>, texts: Vec<String>) -> Vec<String> {
        let mut name = basename(&plain(&words[0][0]));
        if self.guard.patches { self.applies(&words, &given, &texts); }
        if writers::runs_another(&name) {
            let other = |w: &Vec<String>| { let n = basename(&plain(&w[0])); writers::known(&n) };
            let Some(k) = words.iter().skip(1).position(other) else { return vec![] };
            let before: Vec<Vec<String>> = words.drain(..k + 1).collect();
            if name == "xargs" {
                let mark = before.iter().find_map(|w| w[0].strip_prefix("-I").or(w[0].strip_prefix("--replace=")).map(str::to_string));
                match mark {
                    Some(m) => { let m = if m.is_empty() { "{}".to_string() } else { m }; for w in &mut words { if w.iter().any(|x| x.contains(&m)) && !given.is_empty() { *w = w.iter().flat_map(|x| given.iter().map(|g| x.replace(&m, g))).collect(); } } }
                    None => if !given.is_empty() { words.push(given.clone()) },
                }
            }
            for w in &before { if let Some((n, v)) = assignment(&w[0]) { let v = vec![self.tilde(v)]; self.vars.insert(n.into(), v); } }
            // What it applies was read already (launch.rs), in the folder it runs in.
            if self.guard.patches && !self.shown { return self.as_shown(true, |r| r.named(words, given, texts)); }
            name = basename(&plain(&words[0][0]));
            if writers::runs_another(&name) { return self.named(words, given, texts); }
        }
        let args: Vec<Vec<String>> = words.split_off(1);
        let flat: Vec<String> = args.iter().flatten().cloned().collect();
        match name.as_str() {
            "for" | "select" => { if let (Some(n), true) = (args.first(), args.len() > 2) { self.vars.insert(n[0].clone(), args[2..].iter().flatten().cloned().collect()); } }
            "read" => { let v = if given.is_empty() { vec![UNREAD.to_string()] } else { given }; for n in flat.iter().filter(|a| !a.starts_with('-')) { self.vars.insert(n.clone(), v.clone()); } }
            "cd" | "pushd" => self.cd(flat.iter().find(|a| !a.starts_with('-') || *a == "-").map(String::as_str)),
            "popd" => self.cd(Some("-")),
            "pwd" => return self.var("PWD"),
            "eval" => { let s = plain(&flat.join(" ")); return self.all(&lex(&s), vec![]); }
            n if writers::SHELLS.contains(&n) => {
                let script = args.iter().position(|a| a[0].starts_with('-') && !a[0].starts_with("--") && a[0].ends_with('c')).and_then(|k| args.get(k + 1));
                let scripts = match script { Some(s) => s.clone(), None => [given, texts].concat() };
                let was = std::mem::replace(&mut self.zsh, n == "zsh");
                // What it applies was read already (launch.rs).
                self.as_shown(true, |r| for s in scripts { let s = plain(&s); r.aside(&lex(&s), vec![]); });
                self.zsh = was;
            }
            // What these print is their words, or files under them.
            "echo" | "printf" => return flat.iter().filter(|a| !a.starts_with('-')).cloned().collect(),
            "realpath" | "readlink" => return flat.iter().filter(|a| !a.starts_with('-')).cloned().collect(),
            "dirname" => return flat.iter().map(|a| dirname(a)).collect(),
            "basename" => return flat.iter().take(1).map(|a| basename(a)).collect(),
            "ls" => return self.inside(&flat),
            "cat" if !texts.is_empty() => return texts,
            "find" => return self.find(&args),
            // What passes lines through, with no file of its own named.
            "sort" | "head" | "tail" | "grep" | "uniq" if !given.is_empty() => return given,
            n => writers::written(self, n, &args),
        }
        vec![]
    }
    /// `shown`: an `apply_patch` in what follows is text, and runs nowhere.
    fn as_shown<T>(&mut self, shown: bool, f: impl FnOnce(&mut Self) -> T) -> T {
        let was = std::mem::replace(&mut self.shown, shown);
        let out = f(self);
        self.shown = was;
        out
    }
    pub(super) fn cd(&mut self, to: Option<&str>) {
        let next = match to { None => self.files("~").into_iter().next(), Some("-") => self.old.clone(), Some(w) => self.files(w).into_iter().next() };
        self.old = std::mem::replace(&mut self.cwd, next);
    }
    fn find(&mut self, args: &[Vec<String>]) -> Vec<String> {
        let k = args.iter().position(|a| a[0].starts_with(['-', '!', '('])).unwrap_or(args.len());
        let roots: Vec<String> = args[..k].iter().flatten().cloned().collect();
        let mut i = k;
        while i < args.len() {
            match args[i][0].as_str() {
                "-delete" => for r in &roots { self.writes(r); },
                "-fprint" | "-fprintf" | "-fls" | "-fprint0" => { if let Some(f) = args.get(i + 1) { for f in f { self.writes(f); } } }
                "-exec" | "-execdir" | "-ok" | "-okdir" => {
                    let end = args[i + 1..].iter().position(|a| matches!(a[0].as_str(), ";" | "+")).map(|e| i + 1 + e).unwrap_or(args.len());
                    let words: Vec<Vec<String>> = args[i + 1..end].iter().map(|w| if plain(&w[0]).contains("{}") { w.iter().flat_map(|x| roots.iter().map(move |r| plain(x).replace("{}", r))).collect() } else { w.clone() }).collect();
                    if !words.is_empty() { self.named(words, vec![], vec![]); }
                    i = end;
                }
                _ => {}
            }
            i += 1;
        }
        self.inside(&roots)
    }
}
pub fn basename(s: &str) -> String { s.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string() }
fn dirname(s: &str) -> String { Path::new(s).parent().map(|p| p.display().to_string()).filter(|p| !p.is_empty()).unwrap_or_else(|| ".".into()) }
fn assignment(w: &str) -> Option<(&str, &str)> {
    let (k, v) = w.split_once('=')?;
    let name = k.trim_end_matches('+');
    (!name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some((name, v))
}
/// `a{b,c}d` is `abd` and `acd`.
fn braces(s: &str) -> Vec<String> {
    let cs: Vec<char> = s.chars().collect();
    for open in (0..cs.len()).filter(|k| cs[*k] == '{') {
        let (mut depth, mut cuts, mut end) = (0, vec![open], None);
        for k in open..cs.len() {
            match cs[k] { '{' => depth += 1, ',' if depth == 1 => cuts.push(k), '}' => { depth -= 1; if depth == 0 { cuts.push(k); end = Some(k); break; } } _ => {} }
        }
        let Some(end) = end.filter(|_| cuts.len() > 2) else { continue };
        let text = |a: usize, b: usize| cs[a..b].iter().collect::<String>();
        return cuts.windows(2).flat_map(|w| braces(&format!("{}{}{}", text(0, open), text(w[0] + 1, w[1]), text(end + 1, cs.len())))).take(MOST).collect();
    }
    vec![s.to_string()]
}
