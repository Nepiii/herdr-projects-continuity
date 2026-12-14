//! Another machine's words as this one prints them: each task they name, by that machine's own names (its repos and
//! their keys, which its answers send as `names`), written `machine:repo/n` before it is shown (docs/other-machines.md).
//! One function for every answer (an action's, `details`, `list`'s notes). Titles and descriptions are never changed. A
//! machine on an older version sends no names: its words are not guessed at, but shown marked as its own.
use crate::json::*;

/// This machine's names, sent with its answers: every repo its board knows, with its key (null: none).
pub fn names() -> Value {
    let keys = crate::store::keys::repo_keys();
    let mut o: Obj = crate::store::repos::known_repos().keys().map(|r| (r.clone(), json!(null))).collect();
    for (r, k) in keys { o.put(&r, json!(k)); }
    Value::Object(o)
}

fn token() -> &'static regex::Regex {
    static T: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    T.get_or_init(|| regex::Regex::new(r"(^|[^A-Za-z0-9_.@?/+:#\-])(?:([a-z][a-z0-9_.+\-]*)/|([A-Za-z][A-Za-z0-9]*)-)([0-9]+)\b").unwrap())
}
/// The repo a name of machine `names` stands for: a repo of it (`web/1`), or a key of one (`LOC-1`, `loc-1`).
fn repo_of<'a>(names: &'a Obj, repo: Option<&str>, key: Option<&str>) -> Option<&'a str> {
    if let Some(r) = repo { return names.get_key_value(r).map(|(r, _)| r.as_str()); }
    let key = key?;
    names.iter().find(|(_, k)| k.as_str().is_some_and(|k| k.eq_ignore_ascii_case(key))).map(|(r, _)| r.as_str())
}
/// Words of machine `label`, each task they name written with that machine first (`queued after LOC-1` ->
/// `queued after vm-a:web/1`). None: it sent no names (an older version).
pub fn theirs(label: &str, names: &Value, text: &str) -> Option<String> {
    let names = names.as_object()?;
    Some(token().replace_all(text, |c: &regex::Captures| {
        let after = &text[c.get(0).unwrap().end()..];
        let named = repo_of(names, c.get(2).map(|m| m.as_str()), c.get(3).map(|m| m.as_str())).filter(|_| !after.starts_with(['/', '#']));
        match named { Some(r) => format!("{}{}:{r}/{}", &c[1], label, &c[4]), None => c[0].to_string() }
    }).into_owned())
}
/// Words of another machine shown as its own, untouched: what an older version sends, with no names to read them by.
/// Its name is not said again in them: said before them already, a name like a key (`LOC-1`) would read as a task.
pub fn marked(text: &str) -> String { format!("«{text}» (that machine's own words: it runs an older version, so the tasks they name are not this machine's)") }
/// Whether words could name a task: a repo/n or a key.
pub fn name_a_task(text: &str) -> bool { token().is_match(text) }
/// Its words as they are shown: translated, else marked (only words that could name a task are marked).
pub fn shown(label: &str, names: &Value, text: &str) -> String {
    theirs(label, names, text).unwrap_or_else(|| if name_a_task(text) { marked(text) } else { text.to_string() })
}
/// The same for every text of an answer (`details`, a row of `list`), its titles and descriptions left as they are.
pub fn all(label: &str, names: &Value, v: &mut Value) {
    match v {
        Value::String(s) => *s = shown(label, names, s),
        Value::Array(a) => a.iter_mut().for_each(|x| all(label, names, x)),
        Value::Object(o) => for (k, x) in o.iter_mut() { if !["title", "description", "machine"].contains(&k.as_str()) { all(label, names, x); } },
        _ => {}
    }
}
