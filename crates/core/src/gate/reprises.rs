//! A fault that comes back: the reviewer's `repete` marks, checked; each family's reprises counted; and what that asks
//! of the agent: a property test the first time, a change of structure from the second, with every form seen.
use super::{line, split};
use crate::json::*;

/// The words that change the method from a family's second reprise on.
pub const STRUCTURE: &str = "Change the structure instead of adding one more case";

/// Why a verdict's `repete` marks are refused: each must name a finding of an earlier round (`known`). A finding
/// without the key has no mark; a key that is there, null or blank too, must name one.
pub fn bad_repete(list: &Value, known: &[String]) -> Option<String> {
    let bad = list.as_array()?.iter().filter_map(|f| f.as_object()?.get("repete")).find(|r| !r.as_str().is_some_and(|s| known.iter().any(|k| k == s.trim())))?;
    let names = if known.is_empty() { "there is none".to_string() } else { known.join(", ") };
    Some(format!("repete {} names no finding of an earlier round of this task ({names})", line(bad, 60)))
}
/// Written on each finding of a stamped review that holds the work back and is marked `repete`: `reprises`, how many of
/// the task's reviews, this one among them, hold such a finding of its family. A family is a chain of `repete`.
pub fn count_reprises(rv: &mut Obj, history: &[Value]) {
    let marked: Vec<Vec<(String, String)>> = history.iter().chain(std::iter::once(&Value::Object(rv.clone())))
        .map(|e| split(e, None).required.iter().filter(|f| f.b("repete")).map(|f| (f.t("id"), f.t("repete"))).collect()).collect();
    let links = links(history, rv.arr("findings"));
    let held: Vec<String> = marked.last().map(|m| m.iter().map(|(id, _)| id.clone()).collect()).unwrap_or_default();
    let findings: Vec<Value> = rv.arr("findings").iter().map(|f| {
        let mut f = f.clone();
        if held.contains(&f.t("id")) {
            let fam = family(&links, f.s("id"));
            f["reprises"] = json!(marked.iter().filter(|m| m.iter().any(|(id, _)| fam.contains(id))).count());
        }
        f
    }).collect();
    rv.put("findings", findings);
}
/// Every `repete` link of the task's findings, these among them.
fn links(history: &[Value], these: &[Value]) -> Vec<(String, String)> {
    let mut l: Vec<(String, String)> = history.iter().flat_map(|e| e.arr("findings")).chain(these).filter(|f| f.b("repete")).map(|f| (f.t("id"), f.t("repete"))).collect();
    l.dedup();
    l
}
/// The ids of a finding's family: every id the links join to it, either way.
fn family(links: &[(String, String)], id: &str) -> Vec<String> {
    let mut all = vec![id.to_string()];
    let mut i = 0;
    while i < all.len() { for (a, b) in links { for (x, y) in [(a, b), (b, a)] { if *x == all[i] && !all.contains(y) { all.push(y.clone()); } } } i += 1; }
    all
}
/// A value as canonical JSON: the keys of every object sorted.
fn canonical(v: &Value) -> String {
    match v {
        Value::Object(o) => { let mut k: Vec<&String> = o.keys().collect(); k.sort(); format!("{{{}}}", k.iter().map(|k| format!("{}:{}", Value::String((*k).clone()), canonical(&o[*k]))).collect::<Vec<_>>().join(",")) }
        Value::Array(a) => format!("[{}]", a.iter().map(canonical).collect::<Vec<_>>().join(",")),
        v => v.to_string(),
    }
}
/// What tells one form from another: the print of its subject, its proof as they were written and the kind of that
/// proof (a text, or fields), kept apart in one canonical JSON object, never joined by a separator: a text that copies
/// a JSON object and that object are two forms.
fn print(f: &Value) -> String {
    let proof = whole_proof(f);
    let kind = if proof.is_string() { "text" } else { "object" };
    sha1_smol::Sha1::from(canonical(&json!({ "kind": kind, "subject": subject(f), "proof": proof }))).digest().to_string()
}
/// A whole subject or proof as its excerpt shows it: its JSON (a text quoted, fields as an object), control characters
/// escaped, and ⏎ too (`\u23ce`), so that two that differ never show the same.
fn shown(v: &Value) -> String { canonical(v).replace('⏎', "\\u23ce") }
/// Its whole subject and its whole proof, kept apart when they were not kept as written.
fn subject(f: &Value) -> String { if f.b("subjectWhole") { f.t("subjectWhole") } else { f.t("subject") } }
fn whole_proof(f: &Value) -> Value { if f.b("proofWhole") { f.at("proofWhole").clone() } else { json!(f.s("proof")) } }
/// The review as it is sent: each finding at its second reprise or more given `formes`, every form of its family the
/// task's earlier reviews named, in the order they came. A form is a finding as one review saw it: the same id and
/// subject in two reviews with another proof are two forms. Read from the whole history, a review saved before this
/// rule included; the review itself, the history's last entry when it holds it, is left out.
pub fn with_forms(rv: &Value, history: &[Value]) -> Value {
    let own = |e: &Value| e.arr("findings").iter().map(|f| (f.t("id"), print(f))).collect::<Vec<_>>();
    let last_is_mine = history.last().is_some_and(|e| own(e) == own(rv));
    let others: Vec<&Value> = history[..history.len() - usize::from(last_is_mine)].iter().collect();
    let all: Vec<Value> = others.iter().map(|e| (*e).clone()).collect();
    let links = links(&all, rv.arr("findings"));
    let mut out = rv.clone();
    let Some(list) = out.get_mut("findings").and_then(|v| v.as_array_mut()) else { return out };
    for f in list.iter_mut().filter(|f| f.i("reprises") >= 2) {
        let fam = family(&links, f.s("id"));
        let mut seen: Vec<(String, String)> = vec![];
        let mut forms: Vec<Form> = vec![];
        for e in others.iter().flat_map(|e| e.arr("findings")).filter(|e| fam.contains(&e.t("id"))) {
            let key = (e.t("id"), print(e));
            if seen.contains(&key) { continue; }
            seen.push(key);
            forms.push(Form { id: e.t("id"), subject: (crate::text::squash(&subject(e)), shown(&json!(subject(e)))), proof: (crate::text::squash(e.s("proof")), shown(&whole_proof(e))) });
        }
        f["formes"] = json!(lines(&forms));
    }
    out
}
/// A form as the list shows it: its id, then its subject and its proof, each as shown and whole.
struct Form { id: String, subject: (String, String), proof: (String, String) }
/// Each form's line. Its subject and its proof are each shown, and when another form of the list shows the same one
/// though its whole one differs (cut, spaces or lines put on one, fields joined), the words of its whole one around the
/// first character where they differ follow, as JSON with its control characters and ⏎ escaped: two forms never read
/// the same.
fn lines(forms: &[Form]) -> Vec<String> {
    forms.iter().enumerate().map(|(i, f)| {
        let part = |get: fn(&Form) -> &(String, String)| {
            let (shown, whole) = get(f);
            let mine: Vec<char> = whole.chars().collect();
            let mut at: Vec<usize> = forms.iter().enumerate().filter(|(j, o)| *j != i && get(o).0 == *shown && get(o).1 != *whole)
                .map(|(_, o)| { let other: Vec<char> = get(o).1.chars().collect(); (0..mine.len().max(other.len())).find(|k| mine.get(*k) != other.get(*k)).unwrap_or(0) }).collect();
            at.sort_unstable(); at.dedup();
            let words = at.iter().map(|k| format!("«{}»", mine[k.saturating_sub(60).min(mine.len())..(k + 60).min(mine.len())].iter().collect::<String>())).collect::<Vec<_>>().join(", ");
            if words.is_empty() { shown.clone() } else { format!("{shown} [where it differs: {words}]") }
        };
        let (subject, proof) = (part(|f| &f.subject), part(|f| &f.proof));
        format!("{}: {subject}{}", f.id, if f.proof.0.is_empty() { String::new() } else { format!(" (proof: {proof})") })
    }).collect()
}
/// What a fault that came back asks of the agent beyond its fix: a property test the first time its family comes back;
/// from the second, a change of structure, with every form already seen.
pub(super) fn method(required: &[Value]) -> String {
    let first = required.iter().filter(|f| f.i("reprises") == 1).map(|f| format!("- {} (repete {})", f.s("subject"), f.s("repete"))).collect::<Vec<_>>().join("\n");
    let again = required.iter().filter(|f| f.i("reprises") >= 2).map(|f| {
        let seen = f.arr("formes").iter().map(|x| format!("\n  - {}", text(x))).collect::<String>();
        format!("- {} (repete {}, reprise {}){}", f.s("subject"), f.s("repete"), f.i("reprises"), if seen.is_empty() { seen } else { format!("\n  Forms already seen:{seen}") })
    }).collect::<Vec<_>>().join("\n");
    let mut out: Vec<String> = vec![];
    if !first.is_empty() { out.push(format!("These take up a fault of an earlier round:\n{first}\nBefore you fix them, write a property test of the whole family that fails on the fault; then fix it, and the test passes.")); }
    if !again.is_empty() { out.push(format!("These keep coming back, a new form each round:\n{again}\n{STRUCTURE}: normalize the input once, where it enters, so that every form above becomes one; or accept only a closed list of forms and refuse the rest; or reduce the scope to what you can close.")); }
    out.join("\n\n")
}
