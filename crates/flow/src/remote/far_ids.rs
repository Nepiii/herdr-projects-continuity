//! Another machine's task as this machine shows it: every `repo/<n>` its machine said (in its words or in its answer's
//! fields) becomes `<machine>:repo/<n>`, its real id there, which `say_ids` never takes for this machine's (store/keys.rs).
//! The one way an answer of another machine is shown: no key of this machine ever names a task of another, and no key
//! of that machine is put in its place.
use crate::json::*;

/// `text` with each `repo/<n>` (an attempt's `repo/<n>a` too) that stands alone put after `label:`.
pub fn qualify(label: &str, text: &str) -> String {
    static ID: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = ID.get_or_init(|| regex::Regex::new(r"[A-Za-z0-9_][A-Za-z0-9_.\-]*/[0-9]+[a-e]?").unwrap());
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let (mut out, mut at) = (String::new(), 0);
    for m in re.find_iter(text) {
        let before = text[..m.start()].chars().last().is_none_or(|c| !(word(c) || "/.+-:".contains(c)));
        let after = text[m.end()..].chars().next().is_none_or(|c| !(word(c) || "/#-".contains(c)));
        out.push_str(&text[at..m.start()]);
        if before && after { out.push_str(label); out.push(':'); }
        out.push_str(m.as_str());
        at = m.end();
    }
    out.push_str(&text[at..]);
    out
}
/// The same in every text of an answer, its keys' names left as they are.
pub fn qualify_value(label: &str, v: &Value) -> Value {
    match v {
        Value::String(s) => Value::String(qualify(label, s)),
        Value::Array(a) => Value::Array(a.iter().map(|x| qualify_value(label, x)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), qualify_value(label, x))).collect()),
        other => other.clone(),
    }
}
