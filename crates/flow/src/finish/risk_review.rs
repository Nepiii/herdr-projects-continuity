//! The risk review (docs/risk-review.md): before a risky task waits for its yes, the reviewer's program looks at its
//! risks only, at `reviewer.riskEffort` (`high` by default), and the board keeps its verdict with the effort it really
//! ran at (`riskReview`). The approval message and `details` say it. A coordinator's yes to a risky task needs that
//! verdict, passed, on the reviewed commit, at `high` at least; your own yes needs nothing.
use super::review::run_review_with;
use super::review_once::Plan;
use crate::board_rule::reviewer_board_rule;
use crate::clock::now;
use crate::err::Res;
use crate::json::*;
use crate::runner::Guard;
use crate::store::tasks::one_line;
use std::path::Path;

/// The task's last verdict: `{ head, meets, text, findings, effort, by, at }`, or `{ head, effort, error, at }`.
pub const KEY: &str = "riskReview";
/// The levels that are `high` at least, in every program that takes one.
const HIGH: [&str; 4] = ["high", "xhigh", "max", "ultra"];
pub fn high(effort: &str) -> bool { HIGH.contains(&effort) }
fn known(t: &Obj, head: &str) -> bool { !head.is_empty() && t.at(KEY).s("head") == head && !t.at(KEY).b("error") }

/// The risk review of the commit that would land, when the task is risky at it. True: the world moved on (stopped).
pub fn run(id: &str, g: &mut Guard, change: &Value, ch: &Obj, text: &str) -> Res<bool> {
    let t = g.check()?;
    let head = change.t("head");
    if !crate::risk_class::risky(&t) || t.at("risk").s("head") != head || known(&t, &head) { return Ok(false); }
    let effort = text_of(ch.at("reviewer.riskEffort"));
    let criteria: Vec<String> = t.at("risk").arr("criteria").iter().map(|c| c.t("text")).collect();
    let proofs = strings(t.at("risk").at("proofs"));
    let (h, range) = (head.clone(), change.t("range"));
    let h2 = head.clone();
    let spec = Plan { brief: Box::new(move |t, dir| brief(t, dir, &h, &range, &criteria, &proofs)), read: Some(Box::new(move |raw| read(raw, &h2))), risk: Some(effort.clone()) };
    let r = run_review_with(id, g, text, Some(change), true, ch, "", Some(&spec))?;
    if r.aborted { return Ok(true); }
    let v = match r.review {
        Some(mut v) => { v.put("head", head.as_str()); v.put("at", now()); v.del("listed"); v }
        None => obj(json!({ "head": head, "effort": effort, "by": r.by, "error": one_line(&r.error, 2000), "at": now() })),
    };
    g.set(|t| t.put(KEY, Value::Object(v)))?;
    Ok(false)
}
fn text_of(v: &Value) -> String { let s = text(v); if s.is_empty() { "default".into() } else { s } }

pub fn brief(t: &Obj, dir: &Path, head: &str, range: &str, criteria: &[String], proofs: &[String]) -> String {
    [
        "You are the risk reviewer. The task below is risky: Jean's rule is that a risky task is judged at a high effort before anyone says yes to it. Another reviewer already looked at the whole change; you look at its risks only, and deeply.".to_string(),
        format!("What made it risky, as the board computed it:\n{}", criteria.iter().map(|c| format!("- {c}")).collect::<Vec<_>>().join("\n")),
        if proofs.is_empty() { String::new() } else { format!("Its proofs (the plan, verify's output, the pull request): {}", proofs.join(", ")) },
        format!("The commit is {head}; the change is `git diff {range}`. Read only what touches these risks, and what it reaches: a database migration (is it reversible, does it lose data, does it run through the repo's own migration command), the paths the repo declares risky (`.risk-paths`), what runs in production, money billed (amounts before and after, the months frozen), and what a client or any third party receives (messages, drafts, files, screens). Check each against the task's plan and the proofs: run what can be run without touching production or anyone outside."),
        "Change, commit, push or merge nothing in the repository. Never write to a production system, never send anything to anyone: whatever you alter is put back.".into(),
        reviewer_board_rule(), crate::temp::rule(t),
        format!("Task: {}", t.s("title")),
        format!("Last of all, save your verdict as JSON in {}/verdict.json, then stop. The board keeps it on the task and shows it to whoever says yes. Its shape: {{\"commit\": \"{head}\", \"meets\": <true when these risks are handled and proven, false otherwise>, \"text\": \"<two or three plain sentences in French: your judgement of the risks>\", \"findings\": [{{\"severity\": \"<critical, major or minor>\", \"subject\": \"<one sentence: what is wrong or unproven>\", \"where\": \"<the file or place>\", \"proof\": {{\"ran\": \"<the command or action>\", \"saw\": \"<the result>\"}}}}, ...]}}. Do not invent findings.", dir.display()),
    ].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
}
/// Its verdict, for `head`: None for another commit, an error for one that cannot be read.
pub fn read(raw: &str, head: &str) -> Res<Option<Obj>> {
    let j: Value = serde_json::from_str(raw)?;
    if !j.at("meets").is_boolean() || j.s("text").trim().is_empty() || (j.has("findings") && !j.at("findings").is_array()) { crate::fail!("no valid verdict: it needs meets (true or false), text and findings"); }
    let c = j.t("commit").trim().to_lowercase();
    if c.len() < 7 || !head.to_lowercase().starts_with(&c) { return Ok(None); }
    let findings: Vec<Value> = j.arr("findings").iter().map(|f| json!({ "severity": f.t("severity"), "subject": crate::text::squash(f.s("subject")), "where": f.t("where"), "proof": f.at("proof").clone() })).collect();
    Ok(Some(obj(json!({ "meets": j.at("meets"), "text": crate::text::squash(j.s("text")), "findings": findings }))))
}
/// What the approval message says of it, for the reviewed commit: the effort that judged the risk, and its answer.
pub fn said(t: &Obj) -> String {
    let v = t.at(KEY);
    if !crate::risk_class::risky(t) { return String::new(); }
    if !v.is_object() || v.s("head") != t.s("reviewedHead") { return "Revue du risque : pas faite sur ce commit.".into(); }
    let who = format!("effort {}{}", v.s("effort"), if v.b("by") { format!(", {}", v.s("by")) } else { String::new() });
    if v.b("error") { return format!("Revue du risque ({who}) : pas de verdict ({}).", one_line(v.s("error"), 200)); }
    let n = v.arr("findings").len();
    format!("Revue du risque ({who}) : {}{} {}", if v.b("meets") { "risques maîtrisés" } else { "risques NON maîtrisés" }, if n == 0 { ".".to_string() } else { format!(", {n} point(s).") }, one_line(v.s("text"), 400))
}
/// Why a coordinator may not say yes to this task in Jean's place: None when a risk review at `high` at least passed on
/// the commit that was reviewed. Asked only of a task that is not ordinary, and never of Jean's own yes.
pub fn refusal(t: &Obj) -> Option<String> {
    let v = t.at(KEY);
    let id = t.s("id");
    // "Ask Jean" says how Jean gives that yes: the key of the board, or the command in a terminal of Jean's own.
    let jean = crate::coordinator::jeans_own::means(t, "risk");
    let again = format!("it runs again when the task comes back to its yes after more work (the board's tell command: tell {id} …); or ask Jean, whose own yes needs none. {jean}");
    if !crate::risk_class::risky(t) { return Some(format!("its class of risk is missing or unreadable, so no risk review could judge it: ask Jean. {jean}")); }
    if !v.is_object() || v.s("head") != t.s("reviewedHead") { return Some(format!("no risk review on the commit that was reviewed: {again}")); }
    if v.b("error") { return Some(format!("its risk review gave no verdict ({}): {again}", one_line(v.s("error"), 200))); }
    if !high(v.s("effort")) { return Some(format!("its risk review ran at effort {}, below high (reviewer.riskEffort): {again}", v.s("effort"))); }
    if !v.b("meets") { return Some(format!("its risk review (effort {}) found the risks not handled: {}. Send the work back (herdr-projects tell {id} …) or ask Jean. {jean}", v.s("effort"), one_line(v.s("text"), 300))); }
    None
}
