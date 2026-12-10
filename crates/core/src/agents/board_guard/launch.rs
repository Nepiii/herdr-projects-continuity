//! The program a command runs in the end, and how: what stands before it (`env -C dir A=1`, `nohup`, `timeout 5`), read
//! option by option as those programs read them, and for a shell whether it runs a word (`-c`), what it is fed, or a
//! file. Codex's guard alone reads commands so, for the patches they apply; what cannot be read runs nothing here.
use super::lex::lex;
use super::run::{basename, plain, Run};
use super::{patch, writers};

/// The options of one program that take a value: the short ones' letters, and the long ones.
const TAKES: &[(&str, &str, &[&str])] = &[
    ("env", "uCPS", &["unset", "chdir", "split-string"]), ("exec", "a", &[]), ("nice", "n", &["adjustment"]),
    ("timeout", "sk", &["signal", "kill-after"]), ("gtimeout", "sk", &["signal", "kill-after"]),
    ("sudo", "ughpCTUDRr", &["user", "group", "host", "prompt", "chdir", "chroot", "role", "other-user", "close-from", "command-timeout"]),
    ("stdbuf", "ioe", &["input", "output", "error"]), ("caffeinate", "tw", &[]),
    ("xargs", "nPILsdEJRaS", &["max-args", "max-procs", "max-lines", "max-chars", "delimiter", "arg-file"]),
];
enum Opt { Short(char, Option<String>), Long(String, Option<String>) }
/// The options at `k`, and where they end: short ones alone, together or with their value, long ones cut short or not.
fn options(words: &[Vec<String>], mut k: usize, short: &str, long: &[&str]) -> (Vec<Opt>, usize) {
    let mut out = vec![];
    while let Some(w) = words.get(k).map(|w| w[0].clone()).filter(|w| w.len() > 1 && w.starts_with('-')) {
        k += 1;
        if w == "--" { break; }
        let mut next = || { let v = words.get(k).map(|w| w[0].clone()); k += 1; v };
        if let Some(l) = w.strip_prefix("--") {
            let (name, v) = match l.split_once('=') { Some((n, v)) => (n, Some(v.to_string())), None => (l, None) };
            let full = long.iter().find(|x| x.starts_with(name));
            let v = if v.is_none() && full.is_some() { next() } else { v };
            out.push(Opt::Long(full.map(|f| f.to_string()).unwrap_or(name.into()), v));
            continue;
        }
        let cs: Vec<char> = w.chars().skip(1).collect();
        for (i, c) in cs.iter().enumerate() {
            if !short.contains(*c) { out.push(Opt::Short(*c, None)); continue; }
            let rest: String = cs[i + 1..].iter().collect();
            let v = if rest.is_empty() { next() } else { Some(rest) };
            out.push(Opt::Short(*c, v));
            break;
        }
    }
    (out, k)
}
/// What a shell runs.
enum Runs { Word(usize), Fed, Nothing }
fn shell(name: &str, args: &[Vec<String>]) -> Runs {
    let (mut k, mut word, mut fed, mut idle) = (0, false, false, false);
    while let Some(w) = args.get(k).map(|w| plain(&w[0])) {
        if w.len() < 2 || !w.starts_with(['-', '+']) { if w == "-" { k += 1; } break; }
        k += 1;
        if w == "--" { break; }
        if w.starts_with("--") { if matches!(w.as_str(), "--rcfile" | "--init-file") { k += 1; } continue; }
        let on = w.starts_with('-');
        let cs: Vec<char> = w.chars().skip(1).collect();
        for (i, c) in cs.iter().enumerate() {
            match c {
                'c' if on => word = true,
                's' if on => fed = true,
                'n' => idle = on,
                // Its value is the next word; zsh and ksh also take the rest of this one.
                'o' | 'O' => if matches!(name, "zsh" | "ksh") && i + 1 < cs.len() { break; } else { k += 1; },
                _ => {}
            }
        }
    }
    let at = args.get(k).map(|w| plain(&w[0]));
    if idle { Runs::Nothing } else if word { if at.is_some() { Runs::Word(k) } else { Runs::Nothing } }
    else if fed || at.is_none_or(|f| matches!(f.as_str(), "/dev/stdin" | "/dev/fd/0")) { Runs::Fed } else { Runs::Nothing }
}
impl Run<'_> {
    /// The patches this command applies, in the folder it runs in. It leaves the shell where it was.
    pub fn applies(&mut self, words: &[Vec<String>], given: &[String], texts: &[String]) {
        if self.shown || self.depth >= super::run::DEEPEST { return; }
        let was = self.place();
        self.launch(words, given, texts);
        self.back_to(was);
    }
    fn launch(&mut self, words: &[Vec<String>], given: &[String], texts: &[String]) -> Option<()> {
        let word = |k: usize| words.get(k).map(|w| plain(&w[0]));
        let (mut k, mut xargs) = (0, false);
        while matches!(word(k)?.as_str(), "-p" | "--") { k += 1; } // `time -p`
        loop {
            let name = basename(&word(k)?);
            if !writers::runs_another(&name) { break; }
            let (_, short, long) = TAKES.iter().find(|t| t.0 == name).unwrap_or(&("", "", &[]));
            let (opts, end) = options(words, k + 1, short, long);
            k = end;
            let mut dir = None;
            for o in opts {
                match (name.as_str(), o) {
                    ("command", Opt::Short('v' | 'V', _)) | ("sudo", Opt::Short('l' | 'e' | 'v' | 'V' | 'K', _)) | ("sudo", Opt::Short('R', _)) | ("env", Opt::Short('S', _)) => return None,
                    ("env", Opt::Long(l, _)) if l == "split-string" => return None,
                    ("env", Opt::Short('C', v)) | ("sudo", Opt::Short('D', v)) => dir = v,
                    ("env" | "sudo", Opt::Long(l, v)) if l == "chdir" => dir = v,
                    _ => {}
                }
            }
            if name.ends_with("timeout") { k += 1; }
            if name == "env" && word(k).as_deref() == Some("-") { let (more, end) = options(words, k + 1, short, long); k = end; for o in more { if let Opt::Short('C', v) = o { dir = v; } } }
            if matches!(name.as_str(), "env" | "sudo") { while let Some((n, v)) = words.get(k).and_then(|w| w[0].split_once('=')).map(|(n, v)| (n.to_string(), v.to_string())) { self.vars.insert(n, vec![v]); k += 1; } }
            if let Some(d) = dir { self.cd(Some(&d)); }
            xargs |= name == "xargs";
        }
        let name = basename(&word(k)?);
        let args = &words[k + 1..];
        let read: &[String] = if xargs { &[] } else if texts.is_empty() { given } else { texts };
        if name == patch::NAME {
            let all = match args.concat() { a if !a.is_empty() => a, _ if xargs => given.to_vec(), _ => read.to_vec() };
            for p in all { if self.hit.is_none() { self.hit = patch::first_forbidden(&plain(&p), self.cwd.as_deref(), self.guard); } }
        } else if writers::SHELLS.contains(&name.as_str()) {
            let scripts = match shell(&name, args) { Runs::Word(n) => args[n].clone(), Runs::Fed => read.to_vec(), Runs::Nothing => vec![] };
            let zsh = std::mem::replace(&mut self.zsh, name == "zsh");
            for s in scripts { self.aside(&lex(&plain(&s)), vec![]); }
            self.zsh = zsh;
        } else if k > 0 && matches!(name.as_str(), "eval" | "find") {
            self.named(words[k..].to_vec(), given.to_vec(), texts.to_vec());
        }
        Some(())
    }
}
