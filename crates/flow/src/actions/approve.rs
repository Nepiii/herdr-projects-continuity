//! Approve: the yes that ships finished work, and the one given over the board's own failed check.
use super::plan::{approvable, approve_plan};
use super::shared::{say, Said};
use super::talk::tell;
use crate::clock::now;
use crate::err::Res;
use crate::finish::{coordinator_yes, over_check};
use crate::flow;
use crate::json::*;
use crate::research::is_research;
use crate::runner::{runner_alive, spawn_runner};
use crate::status_words::{review_failed, review_tally};
use crate::store::tasks::{assert_unarchived, find, update, Change, Task};

/// Approve: the one decision that ships finished work. An agent's own request for permission gets a yes instead.
/// `seen`: what the human was shown when they said yes (pr, head): if the pull request or the reviewed commit is
/// another one by now, nothing is merged. `anyway`: work whose last review failed, or whose GitHub checks failed, is merged only when asked for so.
/// The fidelity QA's verdict asks for nothing here: it is information (docs/qa.md). `--anyway` is Jean's own only
/// ([who speaks](who-speaks.md)), or a coordinator's under `approve.coordinator yes`, never an agent's session.
pub fn approve(id: &str, seen: Option<(Value, Value)>, anyway: bool) -> Res<Said> { approve_with(id, seen, anyway, "") }
/// The same with its reason (`--why`), kept with a coordinator's yes: one over a risk review that found the risks not
/// handled needs it (finish/risk_review.rs).
pub fn approve_with(id: &str, seen: Option<(Value, Value)>, anyway: bool, why: &str) -> Res<Said> {
    if anyway && !crate::finish::coordinator_yes::as_yours() { crate::fail!("{}", crate::finish::approve_refused::anyway(id)); }
    approve_as(id, seen, anyway, why)
}
/// The same, for a retry of a merge that failed after its yes: `anyway` there is that yes, given before.
pub(super) fn approve_as(id: &str, seen: Option<(Value, Value)>, anyway: bool, why: &str) -> Res<Said> {
    let cur = find(id)?;
    assert_unarchived(&cur)?;
    let moved = |t: &Task| -> Res<()> {
        if let Some((pr, head)) = &seen { if t.s("stage") == "approval" && (pr != t.at("pr") || head != t.at("reviewedHead")) { crate::fail!("{} changed while you were asked. Nothing was merged: look at it again, then approve.", t.s("id")); } }
        Ok(())
    };
    moved(&cur)?;
    if cur.s("stage") == "asks" && cur.s("kind") == "permission" { return tell(cur.s("id"), "Yes, go ahead.", false); }
    if approvable(&cur) { return approve_plan(cur.s("id")); }
    if cur.s("stage") == "pick" { crate::fail!("{0} waits for you to pick one of its attempts, not for a merge: herdr-projects pick {0} <letter>", cur.s("id")); }
    if crate::chat_only::is_chat(&cur) { crate::fail!("{0} is chat only: nothing of it is merged. To end the conversation: herdr-projects finish {0}", cur.s("id")); }
    if is_research(&cur) { crate::fail!("{0} is research only: nothing of it is merged. To merge its change after all, turn that off (herdr-projects set research.only false --task {0}) and delegate it again.", cur.s("id")); }
    // Stopped by the board's own check: over it only on GitHub's green ones and with a reason (finish/over_check.rs).
    if let Some(no) = over_check::not_this_way(&cur, anyway) { crate::fail!("{no}."); }
    if anyway && (over_check::stopped(&cur) || over_check::owed(&cur)) { return over_failed_check(&cur, why); }
    let by_co = crate::finish::coordinator_yes::by_coordinator(); // kept on the task and told to you (coordinator_yes.rs)
    let t = update(cur.s("id"), |t| {
        if t.s("stage") != "approval" { crate::fail!("{} is not waiting for an approval to merge.", t.s("id")); }
        moved(t).and_then(|_| crate::store::reviews::recommendations::require_covered(t))?;
        // A risky task, or one whose class is missing or unreadable, merges on the human's own yes only (docs/risk.md).
        if let Some(why) = (!crate::risk_class::ordinary(t) && !crate::who_speaks::you() && crate::finish::coordinator_yes::delegated()).then(|| crate::finish::risk_review::refusal(t, anyway, why)).flatten() { crate::fail!("{} was not merged: {why}.", t.s("id")); }
        if !crate::risk_class::ordinary(t) && !crate::finish::coordinator_yes::as_yours() { crate::fail!("{}", crate::finish::approve_refused::risky(t)); }
        if review_failed(t) && !anyway {
            let tally = review_tally(t);
            crate::fail!("{0} was not merged: its last review failed{1}. Send the review back with: herdr-projects review {0}. To merge it all the same: herdr-projects approve {0} --anyway", t.s("id"), if tally.is_empty() { tally } else { format!(" ({tally})") });
        }
        // GitHub's checks failed on the commit that would merge (land/checks.rs): refused the same way.
        let checks = crate::land::checks::failed_on(t).filter(|_| crate::land::checks::looked_at(t));
        if let Some(why) = checks.as_ref().filter(|_| !anyway) { crate::fail!("{0} was not merged: {why}. Send the failure to the agent with: herdr-projects fix {0}. To merge it all the same: herdr-projects approve {0} --anyway", t.s("id")); }
        // Main moved and the board could not bring this branch up to date yet: what was reviewed is not what would land.
        if t.b("syncBlocked") { crate::fail!("{} is behind main and cannot be approved yet: {}. The board keeps trying to bring it up to date.", t.s("id"), t.at("syncBlocked").s("why")); }
        if runner_alive(t) { crate::fail!("{} is busy. Try again in a moment.", t.s("id")); }
        t.put("stage", "merging"); t.put("msg", "Merging"); t.put("requireApproval", false); crate::finish::review_limit::mark(t, false); t.put("since", now()); t.put("mergeFailed", false);
        let mut mi = json!({ "approvedAt": now(), "repairs": t.at("mergeIntent").i("repairs"), "verifiedHead": t.at("reviewedHead"), "forced": anyway });
        // Merged in spite of GitHub's failed checks: they are not looked at again for this merge.
        if checks.is_some() { mi["anyway"] = json!(true); t.put("prFailure", Value::Null); }
        t.put("mergeIntent", mi); t.put("checksWait", Value::Null);
        if anyway { crate::finish::rounds::reset(t); } // your merge all the same: `review.total` counts afresh
        if by_co { crate::finish::coordinator_yes::note(t, anyway, why); }
        Ok(Change::Write)
    })?;
    if by_co { crate::finish::coordinator_yes::tell(&t); }
    flow::sidebar::tell_sidebar(&t);
    spawn_runner("land", t.s("id"), &[]);
    let msg = format!("{}: approved, merging", t.s("id"));
    Ok(say(t, msg))
}
/// `--anyway` on a task that the board's own check stopped: with everything such a yes needs there (over_check::ready), its
/// branch goes through the finish line without that check, and merges on GitHub's.
fn over_failed_check(cur: &Task, why: &str) -> Res<Said> {
    let id = cur.s("id");
    if runner_alive(cur) { crate::fail!("{id} is busy. Try again in a moment."); }
    let r = over_check::ready(cur, why).map_err(|no| crate::err::Error::new(format!("{id} was not merged over the board's failed check: {}.", no.trim_end_matches('.'))))?;
    // A retry carries on the yes given before, for the commit it was given for only.
    if !coordinator_yes::as_yours() && cur.at(over_check::KEY).s("head") != r.head { crate::fail!("{}", crate::finish::approve_refused::anyway(id)); }
    let by = if coordinator_yes::as_yours() { json!(crate::who_speaks::speaker()) } else { cur.at(over_check::KEY).at("by").clone() };
    let by_co = coordinator_yes::by_coordinator();
    let t = update(id, |t| {
        // GitHub was asked meanwhile: what was looked at is what the yes is for.
        if runner_alive(t) || ["stage", "failure", "pr", "prHead", "review", "reviews", "risk", "riskReview", over_check::KEY].iter().any(|k| t.at(k) != cur.at(k)) { crate::fail!("{id} changed while it was looked at. Nothing was merged: look at it again, then approve."); }
        crate::store::reviews::recommendations::require_covered(t)?;
        t.put("stage", "checking"); t.put("msg", "Approved over the board's failed check"); t.put("since", now());
        for k in ["requireApproval", "mergeFailed"] { t.put(k, false); }
        for k in ["failure", "checksWait"] { t.put(k, Value::Null); }
        if t.at("prFailure").s("remoteKind") == "checks" { t.put("prFailure", Value::Null); } // read green just now
        crate::finish::review_limit::mark(t, false); crate::finish::rounds::reset(t);
        t.put("prHead", r.pr_head.clone()); t.put("prChecksSeen", true); // none listed later is waited for, never "none to wait for"
        t.put(over_check::KEY, json!({ "head": r.head, "why": why.trim(), "tests": r.tests, "by": by, "at": now() }));
        t.put("mergeIntent", json!({ "approvedAt": now(), "repairs": 0, "verifiedHead": r.head, "forced": true, "overCheck": true }));
        if by_co { coordinator_yes::note(t, true, why); }
        Ok(Change::Write)
    })?;
    if by_co { coordinator_yes::tell(&t); }
    flow::sidebar::tell_sidebar(&t);
    spawn_runner("pipeline", id, &[]);
    Ok(say(t, format!("{id}: approved over the board's failed check, merging on GitHub's")))
}
