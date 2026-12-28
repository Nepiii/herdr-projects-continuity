//! The risk review (docs/risk-review.md): before a risky task waits for its yes, the reviewer's program looks at its
//! risks only, at `reviewer.riskEffort` (`high` by default), and the board keeps its verdict with the effort it really
//! ran at (`riskReview`). The approval message and `details` say it. A coordinator's yes to a risky task needs that
//! verdict, passed, on the reviewed commit, at `high` at least, or, when none of its points is Jean's own (`JEANS`),
//! `--anyway` with its reason and GitHub's checks green: such a verdict first goes back to the agent (`back`). Your own
//! yes needs nothing.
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
    let mut r = run_review_with(id, g, text, Some(change), true, ch, "", Some(&spec))?;
    // No verdict, and its reviewer was started only once: once more by itself.
    if !r.aborted && r.review.is_none() && !r.again { r = run_review_with(id, g, text, Some(change), true, ch, "", Some(&spec))?; }
    if r.aborted { return Ok(true); }
    let v = match r.review {
        Some(mut v) => { v.put("head", head.as_str()); v.put("at", now()); v.del("listed"); v }
        None => obj(json!({ "head": head, "effort": effort, "by": r.by, "error": one_line(&r.error, 2000), "at": now() })),
    };
    g.set(|t| t.put(KEY, Value::Object(v)))?;
    Ok(false)
}
/// It waits for its yes with no verdict of a risk review on the reviewed commit (it failed, or never ran).
fn owed(t: &Obj) -> bool {
    let head = t.s("reviewedHead");
    t.s("stage") == "approval" && crate::risk_class::risky(t) && !head.is_empty() && t.at("risk").s("head") == head && !known(t, head) && !t.b("prFailure") && !t.b("mergeIntent")
}
/// The task is back at its yes with nothing changed (finish/chat.rs): the risk review it still owes runs now, on the
/// same commit, and what follows from it is as after any other. A verdict given is never made again.
pub fn when_back(id: &str, g: &mut Guard) -> Res<()> {
    let t = g.check()?;
    if !owed(&t) || crate::limits::reached::tokens_over(id, "").is_some() { return Ok(()); }
    let Some(change) = crate::flow::git::change_of(&t).filter(|c| c.s("head") == t.s("reviewedHead")) else { return Ok(()) };
    let ch = crate::store::settings::lookup::work(Some(&t));
    if run(id, g, &change, &ch, t.s("summary"))? || back(id, g, &ch)? { return Ok(()); }
    let qa = super::qa::said(&t, t.s("reviewedHead"));
    let note = [t.so("pr").map(|p| format!(" Pull request: {p}")).unwrap_or_default(), if qa.is_empty() { qa } else { format!(" {qa}") }].concat();
    let t = g.set(|t| { t.put("stage", "approval"); let m = if t.b("syncBlocked") { crate::sync::behind_msg(t.at("syncBlocked").s("why")) } else { super::shared::approval_message_with(t, &note) }; t.put("msg", m); })?;
    crate::flow::sidebar::tell_sidebar(&t);
    Ok(())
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
        format!("Last of all, save your verdict as JSON in {}/verdict.json, then stop. The board keeps it on the task and shows it to whoever says yes. Its shape: {{\"commit\": \"{head}\", \"meets\": <true when these risks are handled and proven, false otherwise>, \"text\": \"<two or three plain sentences in French: your judgement of the risks>\", \"findings\": [{{\"severity\": \"<critical, major or minor>\", \"subject\": \"<one sentence: what is wrong or unproven>\", \"where\": \"<the file or place>\", \"category\": \"<one word, below>\", \"proof\": {{\"ran\": \"<the command or action>\", \"saw\": \"<the result>\"}}}}, ...]}}. Do not invent findings, and never conclude meets false without one: a verdict false with no finding is refused. Each finding's category says whether only Jean may let it pass: {}; for any other point (a test, a fingerprint to pin again, an order of work, a reversible step), \"{OTHER}\". One of Jean's own needs its proof, a command you ran and what it showed.", dir.display(), JEANS.iter().map(|(k, l)| format!("\"{k}\" ({l})")).collect::<Vec<_>>().join(", ")),
    ].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
}
/// Its verdict, for `head`: None for another commit, an error for one that cannot be read.
pub fn read(raw: &str, head: &str) -> Res<Option<Obj>> {
    let j: Value = serde_json::from_str(raw)?;
    if !j.at("meets").is_boolean() || j.s("text").trim().is_empty() || (j.has("findings") && !j.at("findings").is_array()) { crate::fail!("no valid verdict: it needs meets (true or false), text and findings"); }
    let c = j.t("commit").trim().to_lowercase();
    if c.len() < 7 || !head.to_lowercase().starts_with(&c) { return Ok(None); }
    // Risks not handled are said by their points: a verdict with none is refused, and the review asked once more.
    if j.at("meets") == &json!(false) && j.arr("findings").is_empty() { crate::refuse!("meets is false and findings is empty: list each risk not handled as a finding, with its category and its proof, or set meets to true"); }
    let findings: Vec<Value> = j.arr("findings").iter().map(|f| json!({ "severity": f.t("severity"), "subject": crate::text::squash(f.s("subject")), "where": f.t("where"), "category": f.t("category").trim().to_lowercase(), "proof": f.at("proof").clone() })).collect();
    Ok(Some(obj(json!({ "meets": j.at("meets"), "text": crate::text::squash(j.s("text")), "findings": findings }))))
}
const TELL: &str = "herdr-projects tell";
/// The command that has the risk review run again with nothing to change: its agent finishes, the task is back at its yes.
fn ask_again(id: &str) -> String { format!("{TELL} {id} \"Nothing to change: finish again.\"") }
/// What the approval message says of it, for the reviewed commit: the effort that judged the risk, and its answer.
pub fn said(t: &Obj) -> String {
    let v = t.at(KEY);
    if !crate::risk_class::risky(t) { return String::new(); }
    if !v.is_object() || v.s("head") != t.s("reviewedHead") { return "Revue du risque : pas faite sur ce commit.".into(); }
    let who = format!("effort {}{}", v.s("effort"), if v.b("by") { format!(", {}", v.s("by")) } else { String::new() });
    if v.b("error") { return format!("Revue du risque ({who}) : pas de verdict ({}). Pour la relancer sur ce commit : {}.", one_line(v.s("error"), 200), ask_again(t.s("id"))); }
    let n = v.arr("findings").len();
    let point = if v.b("meets") { String::new() } else { match for_jean(t) { Some(f) => format!(" Point pour Jean ({}) : {}", label(f.s("category")), one_line(f.s("subject"), 300)), None => " Aucun point réservé à Jean.".into() } };
    format!("Revue du risque ({who}) : {}{} {}{point}", if v.b("meets") { "risques maîtrisés" } else { "risques NON maîtrisés" }, if n == 0 { ".".to_string() } else { format!(", {n} point(s).") }, one_line(v.s("text"), 400))
}
/// Why only Jean may say yes to this task: None when a coordinator may, because a risk review at `high` at least on the
/// commit that was reviewed passed, or found no point of Jean's own. Asked only of a task that is not ordinary.
pub fn jeans(t: &Obj) -> Option<String> {
    let v = t.at(KEY);
    let id = t.s("id");
    // "Ask Jean" says how Jean gives that yes: the key of the board, or the command in a terminal of Jean's own.
    let jean = crate::coordinator::jeans_own::means(t, "risk");
    let or_jean = format!("or ask Jean, whose own yes needs none. {jean}");
    // The board's check comes before it: while that one fails, finishing again only runs the check again.
    let again = if super::over_check::stopped(t) { format!("it runs only once the board's check passed: {or_jean}") } else { format!("it runs again each time the task comes back to its yes, also on this same commit: {}; {or_jean}", ask_again(id)) };
    if !crate::risk_class::risky(t) { return Some(format!("its class of risk is missing or unreadable, so no risk review could judge it: ask Jean. {jean}")); }
    if !v.is_object() || v.s("head") != t.s("reviewedHead") { return Some(format!("no risk review on the commit that was reviewed: {again}")); }
    if v.b("error") { return Some(format!("its risk review gave no verdict ({}): {again}", one_line(v.s("error"), 200))); }
    if !high(v.s("effort")) { return Some(format!("its risk review ran at effort {}, below high (reviewer.riskEffort), and a verdict is not made again on the same commit: raise it, then send more work ({TELL} {id} …); {or_jean}", v.s("effort"))); }
    if let Some(f) = for_jean(t) { return Some(format!("its risk review (effort {}) found the risks not handled, with a point only Jean lets pass ({}): {}. Send the work back (herdr-projects tell {id} …) or ask Jean. {jean}", v.s("effort"), label(f.s("category")), one_line(f.s("subject"), 300))); }
    None
}
/// Why a coordinator may not say yes to this task in Jean's place (`jeans`), or, its risk review found the risks not
/// handled with no point of Jean's, why not yet: that is a failed review, merged only `--anyway` (`anyway`), with its
/// reason (`why`), GitHub's checks green. Never asked of Jean's own yes.
pub fn refusal(t: &Obj, anyway: bool, why: &str) -> Option<String> {
    if let Some(j) = jeans(t) { return Some(j); }
    let (v, id) = (t.at(KEY), t.s("id"));
    if v.b("meets") { return None; }
    let all_the_same = format!("herdr-projects approve {id} --anyway --why \"<your reason>\"");
    if !anyway { return Some(format!("its risk review (effort {}) found the risks not handled: {}. None of its points is Jean's own: it is a failed review. Send the work back (herdr-projects tell {id} …), or, GitHub's checks green, merge it all the same with: {all_the_same}", v.s("effort"), one_line(v.s("text"), 300))); }
    if let Some(c) = crate::land::checks::failed_on(t).filter(|_| crate::land::checks::looked_at(t)) { return Some(format!("{c}: a merge over a risk review that found the risks not handled needs GitHub's checks green. Send the failure to the agent with: herdr-projects fix {id}")); }
    if why.trim().is_empty() { return Some(format!("its risk review found the risks not handled: say why you merge it all the same: {all_the_same}")); }
    None
}

/// Jean's own points (his rule of 08/12/2026): what a coordinator never lets pass in his place, by the word the risk
/// reviewer gives a finding (`category`), and what it means.
pub const JEANS: [(&str, &str); 7] = [
    ("production", "écriture ou suppression en production hors de la commande migration"),
    ("tiers", "message à un tiers ou commentaire visible du client"),
    ("argent", "argent facturé"),
    ("commercial", "engagement commercial"),
    ("regle-metier", "règle métier changée sans source du client"),
    ("secret", "secret ou accès root"),
    ("ecran", "validation d'écran demandée par Jean"),
];
/// The category of a point that is none of Jean's own.
pub const OTHER: &str = "aucune";
fn label(c: &str) -> &'static str { JEANS.iter().find(|(k, _)| *k == c).map(|(_, l)| *l).unwrap_or("point non classé") }
fn proven(p: &Value) -> bool { match p { Value::String(s) => !s.trim().is_empty(), Value::Object(_) => !p.s("ran").trim().is_empty() || !p.s("saw").trim().is_empty(), _ => false } }
/// A point only Jean lets pass: one of his own with its proof, or one whose category the board does not know (a
/// verdict from before the categories, a word the reviewer made up): unclassed, it is his.
pub fn jeans_point(f: &Value) -> bool {
    let c = f.s("category");
    if c == OTHER { return false; }
    if JEANS.iter().any(|(k, _)| *k == c) { proven(f.at("proof")) } else { true }
}
/// The first point only Jean lets pass, of a verdict that found the risks not handled. One that lists no point at all
/// is unclassed as a whole: Jean's, as a point with no category is.
pub fn for_jean(t: &Obj) -> Option<Value> {
    let v = t.at(KEY);
    if v.at("meets") != &json!(false) || v.b("error") { return None; }
    if v.arr("findings").is_empty() { return Some(json!({ "subject": format!("risques non maîtrisés sans aucun point listé : {}", v.s("text")) })); }
    v.arr("findings").iter().find(|f| jeans_point(f)).cloned()
}
/// A verdict on the reviewed commit that found the risks not handled, with no point of Jean's, goes back to the agent
/// as a failed review does: at most `review.rounds` times (`riskRounds`), within `review.total`. True: it went back.
pub fn back(id: &str, g: &mut Guard, ch: &Obj) -> Res<bool> {
    let t = g.check()?;
    let v = t.at(KEY);
    if !crate::risk_class::risky(&t) || v.s("head").is_empty() || v.s("head") != t.s("reviewedHead") || v.b("error") || v.at("meets") != &json!(false) || for_jean(&t).is_some() { return Ok(false); }
    let n = t.i(ROUNDS);
    if n >= ch.i("review.rounds") || super::rounds::at_cap(&t) { return Ok(false); }
    let mut patch = Obj::new();
    patch.put(ROUNDS, n + 1);
    super::rounds::bump(&mut patch, &t, "risk");
    crate::flow::send::send_own(id, &message(v), "review", false, patch, 0)?;
    Ok(true)
}
/// How many times a risk review sent the work back by itself.
pub const ROUNDS: &str = "riskRounds";
/// What the agent is told: the verdict and each of its points.
pub fn message(v: &Value) -> String {
    let points: Vec<String> = v.arr("findings").iter().map(|f| {
        let p = f.at("proof");
        let proof = if p.is_object() { format!("{} → {}", p.s("ran"), p.s("saw")) } else { text(p) };
        format!("- {}: {}{}{}", f.s("severity"), f.s("subject"), if f.s("where").is_empty() { String::new() } else { format!(" ({})", f.s("where")) }, if proof.trim().is_empty() || proof.trim() == "→" { String::new() } else { format!("\n  Proof: {proof}") })
    }).collect();
    format!("The risk review (effort {}) found the risks of your change not handled: {}\n\n{}\n\nHandle each of these points and prove it, then finish again. The risk review runs again on your new commit.", v.s("effort"), v.s("text"), points.join("\n"))
}
