//! The declaration of risk of a repo, `.risk-paths` at its root: one path a line, and the criteria that apply to it,
//! with the words of the repo that uses them (the lists of verify's output, the columns of the plan's amounts). A
//! declaration in the older form (`@montants` alone, `@tiers <register>` alone) takes those words from a private file
//! of the machine, `~/.config/herdr-projects/risk-words.txt`: it is read as it was, and no repo's words are in the code.
use std::path::PathBuf;

pub const FILE: &str = ".risk-paths";
/// The words of the older form, on this machine, unless HERDR_PROJECTS_RISK_WORDS names another file: the lines
/// `@montants <list> <column>[,<column>…]`, `@vide <list> <words>` and `@brouillons <list>`, `#` comments.
pub const WORDS: &str = "~/.config/herdr-projects/risk-words.txt";
pub fn words_path() -> PathBuf {
    if let Some(p) = std::env::var_os("HERDR_PROJECTS_RISK_WORDS").filter(|p| !p.is_empty()) { return PathBuf::from(p); }
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(WORDS.trim_start_matches("~/"))
}
/// The words of the older form on this machine: None when there is no such file.
pub fn machine_words() -> Option<String> { std::fs::read_to_string(words_path()).ok() }
#[derive(Debug, PartialEq, Default)]
pub struct Declaration {
    /// Files and folders whose change is risky.
    pub paths: Vec<String>,
    /// What a proposition may touch.
    pub proposition: Vec<String>,
    /// `@montants <list> <column>[,<column>…]`: the amounts count.
    pub amounts: Option<Amounts>,
    /// `@vide <list> <words>`: a list of verify's output that must be empty, and what one of its items means.
    pub empty: Vec<Empty>,
    /// `@tiers <register> <list>`: the register of what third parties receive.
    pub third_parties: Option<String>,
    /// The list of verify's output that holds the drafts for third parties.
    pub drafts: Option<String>,
    /// The folder of verify's outputs, on this machine.
    pub verify: Option<String>,
}
/// The amounts: the list of verify's output that replays them, and the columns that name a row (in the plan's table and
/// in each of the list's rows), before its amount before and after.
#[derive(Debug, PartialEq, Default)]
pub struct Amounts { pub list: String, pub keys: Vec<String> }
#[derive(Debug, PartialEq, Default)]
pub struct Empty { pub list: String, pub words: String }
/// A path of the repo as git names it, with no `/` at its end.
fn path(p: &str) -> Result<String, String> {
    let p = p.trim_end_matches('/');
    if p.is_empty() || p.contains('*') || p.split('/').any(|x| ["", ".", ".."].contains(&x)) { return Err(format!("« {p} » n'est pas un chemin du dépôt")); }
    Ok(p.to_string())
}
/// The name of a list of verify's output, or of a field of its rows: one word.
fn name(n: &str) -> Option<String> { (!n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')).then(|| n.to_string()) }
fn under(file: &str, folder: &str) -> bool { file == folder || file.strip_prefix(folder).is_some_and(|r| r.starts_with('/')) }
impl Declaration {
    /// A line that is none of these makes the whole declaration unreadable. `words`: those of the older form, from
    /// this machine (machine_words); an older line without them cannot be read.
    pub fn of(text: &str, words: Option<&str>) -> Result<Declaration, String> {
        let d = Self::lines(text, words, false)?;
        // The criteria's other half is what verify gives: with nowhere to read it, it is missing.
        if (d.amounts.is_some() || !d.empty.is_empty() || d.third_parties.is_some()) && d.verify.is_none() { return Err("@montants, @vide ou @tiers sans @verify".into()); }
        Ok(d)
    }
    /// The words of the older form, read: its `@montants`, its `@vide` lines and its `@brouillons`.
    fn older(words: Option<&str>, line: &str) -> Result<Declaration, String> {
        let Some(w) = words else { return Err(format!("« {line} » sans ses mots : pas de {WORDS} sur cette machine")) };
        Self::lines(w, None, true).map_err(|e| format!("{WORDS} illisible : {e}"))
    }
    /// `machine`: the text is the machine's file of words, where `@brouillons` is a line.
    fn lines(text: &str, words: Option<&str>, machine: bool) -> Result<Declaration, String> {
        let mut d = Declaration::default();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (word, rest) = line.split_once(char::is_whitespace).map(|(w, r)| (w, r.trim())).unwrap_or((line, ""));
            let unknown = || format!("ligne inconnue « {line} »");
            let two = rest.split_once(char::is_whitespace).map(|(a, b)| (a, b.trim()));
            match (word, rest.is_empty()) {
                ("@montants", false) if d.amounts.is_none() => {
                    let (list, keys) = two.ok_or_else(unknown)?;
                    let keys: Vec<String> = keys.split(',').map(|k| name(k.trim())).collect::<Option<_>>().ok_or_else(unknown)?;
                    d.amounts = Some(Amounts { list: name(list).ok_or_else(unknown)?, keys });
                }
                ("@vide", false) => {
                    let (list, words) = two.ok_or_else(unknown)?;
                    d.empty.push(Empty { list: name(list).ok_or_else(unknown)?, words: words.to_string() });
                }
                // `@tiers <register> <list>`: the list is a last word with no `/` and no `.`; otherwise the whole rest is the
                // register, spaces and all, in the older form.
                ("@tiers", false) if d.third_parties.is_none() => {
                    let newer = rest.rsplit_once(char::is_whitespace).and_then(|(r, l)| name(l).map(|l| (r.trim(), l)));
                    let (register, list) = match newer {
                        Some((r, l)) => (r, l),
                        None => (rest, Self::older(words, line)?.drafts.ok_or_else(|| format!("« {line} » sans ses mots : pas de @brouillons dans {WORDS}"))?),
                    };
                    d.drafts = Some(list);
                    d.third_parties = Some(path(register)?);
                }
                // The older form: the words are this machine's.
                ("@montants", true) if d.amounts.is_none() => {
                    let o = Self::older(words, line)?;
                    d.amounts = Some(o.amounts.ok_or_else(|| format!("« {line} » sans ses mots : pas de @montants dans {WORDS}"))?);
                    d.empty.extend(o.empty);
                }
                ("@brouillons", false) if machine && d.drafts.is_none() => d.drafts = Some(name(rest).ok_or_else(unknown)?),
                ("@verify", false) if d.verify.is_none() && (rest.starts_with('/') || rest.starts_with("~/")) => d.verify = Some(rest.to_string()),
                ("@proposition", false) => d.proposition.push(path(rest)?),
                _ if word.starts_with('@') => return Err(unknown()),
                _ => d.paths.push(path(line)?),
            }
        }
        Ok(d)
    }
    pub fn risky(&self, file: &str) -> bool { self.paths.iter().any(|p| under(file, p)) }
    /// The files a proposition may not touch.
    pub fn outside(&self, files: &[String]) -> Vec<String> { files.iter().filter(|f| *f == FILE || !self.proposition.iter().any(|p| under(f, p))).cloned().collect() }
}
