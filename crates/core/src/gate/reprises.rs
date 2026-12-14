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
/// A form as it is told apart and shown: one canonical JSON object of its id, the kind of its proof, its subject, and
/// all its proof as written, `proof`, `ran` and `saw` apart (one left out is null, an empty one ""). JSON says each the
/// one way: two forms never read the same, and a text, a value it copies, or the same words on one line or on two are
/// other forms.
fn form(f: &Value) -> String {
    let w = written(f);
    let kind = match w.at("proof") { Value::String(_) => "text", Value::Object(_) => "object", Value::Array(_) => "array", Value::Number(_) => "number", Value::Bool(_) => "boolean", Value::Null => "none" };
    canonical(&json!({ "id": f.t("id"), "kind": kind, "subject": subject(f), "proof": w.at("proof"), "ran": w.at("ran"), "saw": w.at("saw") }))
}
/// The findings of a review that the board sent its agent to fix.
fn sent(e: &Value) -> Vec<Value> {
    let fix = super::to_fix(e, true).0;
    match e.get("sent").and_then(|v| v.as_array()) { Some(ids) => fix.into_iter().filter(|f| ids.contains(&json!(f.t("id")))).collect(), None => fix }
}
/// Its whole subject, kept apart when it was not kept as written.
fn subject(f: &Value) -> String { if f.has("subjectWhole") { f.t("subjectWhole") } else { f.t("subject") } }
/// All its proof as written (`written`, gate.rs). A finding read before kept only the proof as one line: that, none when
/// it is empty.
fn written(f: &Value) -> Value {
    if f.at("written").is_object() { return f.at("written").clone(); }
    json!({ "proof": if f.s("proof").is_empty() { Value::Null } else { json!(f.s("proof")) }, "ran": null, "saw": null })
}
/// The review as it is sent: each finding at its second reprise or more given `formes`, every form of its family the
/// task's earlier reviews named, in the order they came, each once. Read from the whole history, a review saved before
/// this rule included; the review itself, the history's last entry when it holds it, is left out.
pub fn with_forms(rv: &Value, history: &[Value]) -> Value {
    let own = |e: &Value| e.arr("findings").iter().map(form).collect::<Vec<_>>();
    let last_is_mine = history.last().is_some_and(|e| own(e) == own(rv));
    let others: Vec<&Value> = history[..history.len() - usize::from(last_is_mine)].iter().collect();
    let all: Vec<Value> = others.iter().map(|e| (*e).clone()).collect();
    let links = links(&all, rv.arr("findings"));
    let mut out = rv.clone();
    let Some(list) = out.get_mut("findings").and_then(|v| v.as_array_mut()) else { return out };
    for f in list.iter_mut().filter(|f| f.i("reprises") >= 2) {
        let fam = family(&links, f.s("id"));
        let mut forms: Vec<String> = vec![];
        // only what the board sent its agent to fix, as it noted it (`sent`, store/reviews.rs): a review never sent gives
        // none; one saved before that note, what it would send by hand (gate::to_fix)
        for e in others.iter().flat_map(|e| sent(e)).filter(|e| fam.contains(&e.t("id"))) {
            let line = form(&e);
            if !forms.contains(&line) { forms.push(line); }
        }
        f["formes"] = json!(forms);
    }
    out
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
