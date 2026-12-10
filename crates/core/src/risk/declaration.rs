//! The declaration of risk of a repo, `.risk-paths` at its root: one path a line, and the criteria that apply to it.

pub const FILE: &str = ".risk-paths";
#[derive(Debug, PartialEq, Default)]
pub struct Declaration {
    /// Files and folders whose change is risky.
    pub paths: Vec<String>,
    /// What a proposition may touch.
    pub proposition: Vec<String>,
    pub amounts: bool,
    /// The register of what third parties receive.
    pub third_parties: Option<String>,
    /// The folder of verify's outputs, on this machine.
    pub verify: Option<String>,
}
/// A path of the repo as git names it, with no `/` at its end.
fn path(p: &str) -> Result<String, String> {
    let p = p.trim_end_matches('/');
    if p.is_empty() || p.contains('*') || p.split('/').any(|x| ["", ".", ".."].contains(&x)) { return Err(format!("« {p} » n'est pas un chemin du dépôt")); }
    Ok(p.to_string())
}
fn under(file: &str, folder: &str) -> bool { file == folder || file.strip_prefix(folder).is_some_and(|r| r.starts_with('/')) }
impl Declaration {
    /// A line that is none of these makes the whole declaration unreadable.
    pub fn of(text: &str) -> Result<Declaration, String> {
        let mut d = Declaration::default();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (word, rest) = line.split_once(char::is_whitespace).map(|(w, r)| (w, r.trim())).unwrap_or((line, ""));
            match (word, rest.is_empty()) {
                ("@montants", true) => d.amounts = true,
                ("@tiers", false) if d.third_parties.is_none() => d.third_parties = Some(path(rest)?),
                ("@verify", false) if d.verify.is_none() && (rest.starts_with('/') || rest.starts_with("~/")) => d.verify = Some(rest.to_string()),
                ("@proposition", false) => d.proposition.push(path(rest)?),
                _ if word.starts_with('@') => return Err(format!("ligne inconnue « {line} »")),
                _ => d.paths.push(path(line)?),
            }
        }
        // The criteria's other half is what verify gives: with nowhere to read it, it is missing.
        if (d.amounts || d.third_parties.is_some()) && d.verify.is_none() { return Err("@montants ou @tiers sans @verify".into()); }
        Ok(d)
    }
    pub fn risky(&self, file: &str) -> bool { self.paths.iter().any(|p| under(file, p)) }
    /// The files a proposition may not touch.
    pub fn outside(&self, files: &[String]) -> Vec<String> { files.iter().filter(|f| *f == FILE || !self.proposition.iter().any(|p| under(f, p))).cloned().collect() }
}
