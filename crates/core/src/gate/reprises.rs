//! A fault that comes back: the reviewer's `repete` marks, checked; each family's reprises counted; and what that asks
//! of the agent: a property test the first time, a change of structure from the second, a stop from the third.
use super::{line, split};
use crate::json::*;

/// The words that change the method from a family's second reprise on.
pub const STRUCTURE: &str = "Change the structure instead of adding one more case";
/// How the reason of a family's stop starts: its restart wants a note (finish/review_limit.rs).
pub const FAMILY_STOP: &str = "the fault of ";
/// From this many reprises of one family nothing goes back by itself: the task stops for a reduced scope or a question.
pub const STOP_AT: i64 = 3;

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
/// The print of a whole proof.
pub fn proof_print(whole: &str) -> String { sha1_smol::Sha1::from(whole).digest().to_string() }
/// What tells one form from another: the print of its whole proof (kept when the proof was cut short; else the proof
/// is whole), never a cut text.
fn print(f: &Value) -> String { if f.b("proofSum") { f.t("proofSum") } else { proof_print(f.s("proof")) } }
/// Its whole subject, kept apart when it was cut short.
fn subject(f: &Value) -> String { if f.b("subjectWhole") { f.t("subjectWhole") } else { f.t("subject") } }
/// The review as it is sent: each finding at its second reprise or more given `formes`, every form of its family the
/// task's earlier reviews named, in the order they came. A form is a finding as one review saw it: the same id and
/// subject in two reviews with another proof are two forms. Read from the whole history, a review saved before this
/// rule included; the review itself, the history's last entry when it holds it, is left out.
pub fn with_forms(rv: &Value, history: &[Value]) -> Value {
    let own = |e: &Value| e.arr("findings").iter().map(|f| (f.t("id"), subject(f), print(f))).collect::<Vec<_>>();
    let last_is_mine = history.last().is_some_and(|e| own(e) == own(rv));
    let others: Vec<&Value> = history[..history.len() - usize::from(last_is_mine)].iter().collect();
    let all: Vec<Value> = others.iter().map(|e| (*e).clone()).collect();
    let links = links(&all, rv.arr("findings"));
    let mut out = rv.clone();
    let Some(list) = out.get_mut("findings").and_then(|v| v.as_array_mut()) else { return out };
    for f in list.iter_mut().filter(|f| f.i("reprises") >= 2) {
        let fam = family(&links, f.s("id"));
        let mut seen: Vec<(String, String, String)> = vec![];
        let mut forms: Vec<(String, String)> = vec![]; // its line as it starts, and its whole proof
        for e in others.iter().flat_map(|e| e.arr("findings")).filter(|e| fam.contains(&e.t("id"))) {
            let key = (e.t("id"), subject(e), print(e));
            if seen.contains(&key) { continue; }
            seen.push(key);
            let proof = crate::text::squash(e.s("proof"));
            let whole = crate::text::squash(&format!("{} — {}", subject(e), if e.b("proofWhole") { e.s("proofWhole") } else { e.s("proof") }));
            forms.push((format!("{}: {}{}", e.s("id"), crate::text::squash(e.s("subject")), if proof.is_empty() { proof } else { format!(" (proof: {proof})") }), whole));
        }
        f["formes"] = json!(lines(&forms));
    }
    out
}
/// Each form's line. Two forms whose lines would read the same (the same start, their proofs cut) each show, after it,
/// the words of their whole proof around the first character where they differ: never two lines alike for two forms.
fn lines(forms: &[(String, String)]) -> Vec<String> {
    forms.iter().enumerate().map(|(i, (line, whole))| {
        let mine: Vec<char> = whole.chars().collect();
        // where it first differs from each other form whose line reads the same: the other shows its words there too
        let mut at: Vec<usize> = forms.iter().enumerate().filter(|(j, (l, w))| *j != i && l == line && w != whole)
            .map(|(_, (_, w))| { let other: Vec<char> = w.chars().collect(); (0..mine.len().max(other.len())).find(|k| mine.get(*k) != other.get(*k)).unwrap_or(0) }).collect();
        at.sort_unstable(); at.dedup();
        if at.is_empty() { return line.clone(); }
        let words = at.iter().map(|k| format!("«{}»", mine[k.saturating_sub(60).min(mine.len())..(k + 60).min(mine.len())].iter().collect::<String>())).collect::<Vec<_>>().join(", ");
        format!("{line} … where it differs: {words}")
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
    if !again.is_empty() { out.push(format!("These keep coming back, a new form each round:\n{again}\n{STRUCTURE}: normalize the input once, where it enters, so that every form above becomes one; or accept only a closed list of forms and refuse the rest; or reduce the scope to what you can close. Say in your pull request which one you chose and why it closes the whole family.")); }
    out.join("\n\n")
}
/// The task stops here: a finding that holds the work back and whose family came back `STOP_AT` times or more. Its
/// words for the task; none when there is no such finding.
pub fn stuck(rv: &Value) -> Option<String> {
    let f = split(rv, None).required.into_iter().find(|f| f.i("reprises") >= STOP_AT)?;
    let forms = f.arr("formes").iter().map(text).collect::<Vec<_>>().join("; ");
    Some(format!("{FAMILY_STOP}{} came back {} times: nothing goes back by itself; restart it with a reduced scope, or ask a question{}", f.s("id"), f.i("reprises"), if forms.is_empty() { forms } else { format!(". Forms already seen: {forms}") }))
}
