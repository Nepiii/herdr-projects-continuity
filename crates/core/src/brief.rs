//! A project's brief: `docs/PROJECT.md` at the top of its repo, written by people or agents and never by the board.
//! Its top part, between two `---` lines, is YAML with a few known fields (`goal`, `deadline` as `YYYY-MM-DD`,
//! `deliverables` as a list of `name: status`, `next`); any of them may be missing, others are passed over, and free
//! text follows. Read here into one plain record, sent as JSON to other machines as it was read: the working days left
//! are worked out by the board that shows it (days.rs), the words of its row and of its coordinator's message in
//! words.rs (docs/project-brief.md).
pub mod days;
pub mod words;

use crate::json::*;
use std::collections::BTreeMap;
use std::path::Path;

/// Where a repo's brief is, from the top of the repo.
pub const FILE: &str = "docs/PROJECT.md";
/// A deliverable's status that counts it as done (in any letter case).
pub const DONE: [&str; 3] = ["done", "delivered", "accepted"];
/// How much of the file is read: its top part must end within it; the free text after it may be as long as it likes.
const MOST: usize = 256 * 1024;

/// A brief as read: its fields, each empty when it is not said, or `unreadable` (the file is there but its top part
/// is not in the brief's format). As JSON it is what goes to another machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brief { pub goal: String, pub deadline: Option<chrono::NaiveDate>, pub deliverables: Vec<(String, String)>, pub next: String, pub unreadable: bool }

impl Brief {
    fn bad() -> Brief { Brief { unreadable: true, ..Default::default() } }
    /// How many deliverables are done, of how many.
    pub fn done(&self) -> (usize, usize) { (self.deliverables.iter().filter(|(_, s)| is_done(s)).count(), self.deliverables.len()) }
    pub fn json(&self) -> Value {
        if self.unreadable { return json!({ "unreadable": true }); }
        json!({ "goal": self.goal, "deadline": self.deadline.map(|d| d.format("%Y-%m-%d").to_string()), "next": self.next,
            "deliverables": self.deliverables.iter().map(|(n, s)| json!({ "name": n, "status": s })).collect::<Vec<_>>() })
    }
    /// A brief as another machine sent it (`json`). Anything else is unreadable, never an error.
    pub fn read_json(v: &Value) -> Brief {
        if !v.is_object() || v.b("unreadable") { return Brief::bad(); }
        let deadline = match v.at("deadline") { Value::Null => None, d => match date(&text(d)) { Some(d) => Some(d), None => return Brief::bad() } };
        let deliverables = v.arr("deliverables").iter().map(|d| (d.t("name"), d.t("status"))).collect();
        Brief { goal: v.t("goal"), deadline, deliverables, next: v.t("next"), unreadable: false }
    }
}
pub fn is_done(status: &str) -> bool { DONE.contains(&status.trim().to_lowercase().as_str()) }
/// A date written `YYYY-MM-DD` exactly: four digits for the year, no sign (chrono alone takes `+262142-12-31`).
fn date(s: &str) -> Option<chrono::NaiveDate> {
    let s = s.trim();
    let shape = s.len() == 10 && s.bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() });
    if !shape { return None; }
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}
/// One field's words: a string as it is, a number or a yes as written; a list or a map is not one field's words.
fn said(v: &Value) -> Option<String> {
    match v { Value::Null => Some(String::new()), Value::String(s) => Some(s.trim().to_string()), Value::Number(n) => Some(n.to_string()), Value::Bool(b) => Some(b.to_string()), _ => None }
}

/// A brief's text read. Its first line must be `---` and its top part must end with another; between them, YAML that
/// is a mapping (or nothing at all). A field of the wrong kind (a deadline that is no date, deliverables that are not
/// a list) makes it unreadable as a whole: half a brief would say less than it seems to.
pub fn parse(text: &str) -> Brief {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines();
    if lines.next().map(|l| l.trim_end()) != Some("---") { return Brief::bad(); }
    let mut top = vec![];
    let mut closed = false;
    for l in lines { if l.trim_end() == "---" || l.trim_end() == "..." { closed = true; break; } top.push(l); }
    if !closed { return Brief::bad(); }
    let yaml = top.join("\n");
    let v = if yaml.trim().is_empty() { Value::Null } else { match crate::agents::skills::read::yaml(&yaml) { Some(v) => v, None => return Brief::bad() } };
    let v = match v { Value::Null => return Brief::default(), Value::Object(o) => o, _ => return Brief::bad() };
    let field = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
    let (Some(goal), Some(next), Some(deadline)) = (said(&field("goal")), said(&field("next")), said(&field("deadline"))) else { return Brief::bad() };
    let deadline = if deadline.is_empty() { None } else { match date(&deadline) { Some(d) => Some(d), None => return Brief::bad() } };
    let deliverables = match field("deliverables") {
        Value::Null => vec![],
        Value::Array(list) => { let mut out = vec![]; for d in &list { match deliverable(d) { Some(x) => out.push(x), None => return Brief::bad() } } out }
        _ => return Brief::bad(),
    };
    Brief { goal, deadline, deliverables, next, unreadable: false }
}
/// One deliverable: `- L1 Search in catalog: done` (YAML reads it as a map of one entry), `- name: L1 … / status:
/// done`, or a name alone, with no status yet.
fn deliverable(d: &Value) -> Option<(String, String)> {
    match d {
        Value::Object(o) if o.contains_key("name") && o.keys().all(|k| k == "name" || k == "status") => Some((said(o.get("name")?)?, said(o.get("status").unwrap_or(&Value::Null))?)),
        Value::Object(o) if o.len() == 1 => { let (k, v) = o.iter().next()?; Some((k.trim().to_string(), said(v)?)) }
        Value::Object(_) => None,
        other => Some((said(other)?, String::new())),
    }
}
/// The brief of the repo at `root`: None where it has no `docs/PROJECT.md` (a folder there, or a file that is not
/// text, is unreadable).
pub fn read(root: &Path) -> Option<Brief> {
    let path = root.join(FILE);
    let meta = std::fs::metadata(&path).ok()?;
    if !meta.is_file() { return Some(Brief::bad()); }
    use std::io::Read;
    let mut bytes = vec![];
    if std::fs::File::open(&path).and_then(|f| f.take(MOST as u64).read_to_end(&mut bytes)).is_err() { return Some(Brief::bad()); }
    // Cut at MOST, the last character may be cut in two: what is before it is read; anything else not text is unreadable.
    let text = match std::str::from_utf8(&bytes) { Ok(t) => t, Err(e) if e.error_len().is_none() => std::str::from_utf8(&bytes[..e.valid_up_to()]).unwrap_or(""), Err(_) => return Some(Brief::bad()) };
    Some(parse(text))
}
/// The briefs of these repos (name → folder), as JSON by repo: those with none are left out.
pub fn of_repos<'a>(roots: impl IntoIterator<Item = (&'a String, &'a String)>) -> BTreeMap<String, Value> {
    roots.into_iter().filter(|(_, f)| !f.is_empty()).filter_map(|(r, f)| read(Path::new(f)).map(|b| (r.clone(), b.json()))).collect()
}
