//! The rules of the publishable guard, read from the repo's `.publishable` (personal paths and machine addresses, the
//! names of a team's private work, the examples allowed, the binary files allowed), and the private list of confidential
//! terms, read from outside the repo.
use regex::Regex;
use std::path::{Path, PathBuf};

/// The file of the rules, at the repo's root.
pub const FILE: &str = ".publishable";
/// Where the private list of confidential terms is, unless HERDR_PROJECTS_TERMS names another file.
pub const TERMS: &str = "~/.config/herdr-projects/termes-confidentiels.txt";

/// What a `place` rule finds.
pub const PLACE: &str = "a personal path or a machine's address";
/// What a `private` rule finds: a ticket, a key or a tool of a team's own work, whose shape is no secret.
pub const PRIVATE: &str = "a name of private work";
/// One rule: its name, what it finds (PLACE or PRIVATE), and its regex.
pub struct Rule { pub name: String, pub what: &'static str, pub re: Regex }
/// The rules, the matches that are examples (a whole match fits one of them), and the binary files allowed by path.
pub struct Rules { pub rules: Vec<Rule>, pub allow: Vec<Regex>, pub binary: Vec<String> }

impl Rules {
    /// `.publishable`'s text read: `place <name> <regex>`, `private <name> <regex>`, `allow <regex>`, `binary <path>`, `#`
    /// comments.
    pub fn parse(text: &str) -> Result<Rules, String> {
        let mut r = Rules { rules: vec![], allow: vec![], binary: vec![] };
        for (n, line) in text.lines().enumerate() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') { continue; }
            let bad = |e: String| format!("{FILE}:{}: {e}", n + 1);
            let (word, rest) = l.split_once(' ').ok_or_else(|| bad("a rule is `place <name> <regex>`, `private <name> <regex>`, `allow <regex>` or `binary <path>`".into()))?;
            match word {
                "allow" => r.allow.push(Regex::new(&format!("^(?:{})$", rest.trim())).map_err(|e| bad(e.to_string()))?),
                "binary" => r.binary.push(rest.trim().to_string()),
                "place" | "private" => {
                    let (name, re) = rest.trim().split_once(' ').ok_or_else(|| bad(format!("`{word}` takes a name and a regex")))?;
                    let what = if word == "place" { PLACE } else { PRIVATE };
                    r.rules.push(Rule { name: name.into(), what, re: Regex::new(re.trim()).map_err(|e| bad(e.to_string()))? });
                }
                "secret" => return Err(bad("secrets are found by gitleaks' own rules (.gitleaks.toml), not here".into())),
                _ => return Err(bad(format!("`{word}` is no kind of rule: place, private, allow or binary"))),
            }
        }
        Ok(r)
    }
    pub fn allowed(&self, found: &str) -> bool { self.allow.iter().any(|a| a.is_match(found)) }
}

/// The private list's path: HERDR_PROJECTS_TERMS, or ~/.config/herdr-projects/termes-confidentiels.txt.
pub fn terms_path() -> PathBuf {
    if let Some(p) = std::env::var_os("HERDR_PROJECTS_TERMS").filter(|p| !p.is_empty()) { return PathBuf::from(p); }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join(TERMS.trim_start_matches("~/"))
}

/// One confidential term, as it is found: its words in any case, with a space, `-`, `_` or `.` between them, as a whole
/// word (no letter or digit just before or after).
pub struct Term { pub re: Regex }

/// The private list read: a term per line, `#` comments. None: there is no such file.
pub fn terms_at(path: &Path) -> Option<Vec<Term>> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(terms_of(&text))
}
pub fn terms_of(text: &str) -> Vec<Term> {
    let sep = crate::re!(r"[\s\-_.]+");
    text.lines().filter_map(|l| {
        let t = l.trim();
        if t.is_empty() || t.starts_with('#') { return None; }
        let words: Vec<String> = sep.split(t).filter(|w| !w.is_empty()).map(regex::escape).collect();
        if words.is_empty() { return None; }
        Regex::new(&format!(r"(?i){}", words.join(r"[\s\-_.]+"))).ok().map(|re| Term { re })
    }).collect()
}
