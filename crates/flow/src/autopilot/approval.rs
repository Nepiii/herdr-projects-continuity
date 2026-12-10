//! The `approval` event of `autopilot.when`: a task of a coordinator's area that starts to wait for approval (risky or
//! not, its review passed or not) wakes that coordinator at once, once per wait, whether its autopilot is on or not. On,
//! it is a reason of its wake (events.rs) that skips `autopilot.gap` and the want of room (tick.rs). Off, only a project
//! coordinator is woken, for its repo's tasks, by the board's own message (`Board: … waits for approval: …`), typed in
//! as soon as it is at rest and starting it when it is closed (`off_tick`). What was seen is kept in its record
//! (`approvals`: each waiting task and when its wait began), shared by both ways, so that turning autopilot on or off
//! wakes nothing twice; the first look only takes note. The line says what waits: the review, the checks, the risk and
//! why.
use super::care::in_area;
use super::record::{change, is_on, words};
use crate::coordinator::co::{Co, Level};
use crate::coordinator::state::{all, get};
use crate::coordinator::task_news::{name_of, startable, text_of};
use crate::json::*;
use crate::status_words::review_failed;
use crate::store::reviews::current_review;

pub const EVENT: &str = "approval";
/// Does it wait for an approval: finished, in `approval`, not held by a failure of the merge or of main's sync (that
/// needs the human: `stuck`).
pub fn waits(t: &Obj) -> bool { t.s("stage") == "approval" && crate::notify::event_at(t) == "ready to approve" }
/// Does `autopilot.when` (as it reads now) name it?
pub fn wanted(when: &str) -> bool { when.split_whitespace().any(|w| w == EVENT) }
/// The tasks of its area that began to wait for approval since its last look, oldest first; its record (`approvals`)
/// brought up to date. A wait is known by when its stage began (`at`): the same wait never comes back.
pub fn fresh(co: &Co, ap: &mut Obj, board: &[Obj]) -> Vec<Obj> {
    let first = !ap.at("approvals").is_object();
    let had = ap.o("approvals").cloned().unwrap_or_default();
    let (mut next, mut out) = (Obj::new(), vec![]);
    for t in board.iter().filter(|t| in_area(co, t) && waits(t)) {
        next.put(t.s("id"), t.i("at"));
        if !first && had.i(t.s("id")) != t.i("at") { out.push(t.clone()); }
    }
    ap.put("approvals", next);
    out.sort_by_key(|t| (t.i("at"), t.t("id")));
    out
}
/// What waits, after its name: `waits for approval: review passed, CI green, risky (a migration)`.
pub fn what(t: &Obj) -> String {
    let tally = crate::status_words::review_tally(t);
    let with = |w: &str| if tally.is_empty() { w.to_string() } else { format!("{w} ({tally})") };
    let review = if current_review(t).is_none() { "no review".into() } else if review_failed(t) { with("review failed") } else { with("review passed") };
    let ci = if t.b("pr") { match t.s("prState") { "passing" => "CI green", "failing" => "CI red", _ => "CI pending" } } else if t.b("checked") { "check passed, no CI" } else { "no check" };
    let risk = if crate::risk_class::risky(t) {
        let why: Vec<String> = t.at("risk").arr("criteria").iter().map(|c| c.t("text")).filter(|s| !s.is_empty()).collect();
        if why.is_empty() { "risky".into() } else { format!("risky ({})", why.join("; ")) }
    } else if crate::risk_class::ordinary(t) { "ordinary".into() } else { "risk not classed".into() };
    // A risky one says the verdict of its risk review and the effort that judged it (finish/risk_review.rs).
    let judged = crate::finish::risk_review::said(t);
    let judged = if judged.is_empty() { judged } else { format!("; {}", judged.trim_end_matches('.')) };
    format!("waits for approval: {review}, {ci}, {risk}{judged}")
}
/// A wake's words: `PRJ-3 waits for approval: …`.
pub fn wake_words(t: &Obj) -> String { format!("{} {}", crate::store::keys::say_id(t.s("id"), &crate::store::keys::repo_keys()), what(t)) }
/// A project coordinator off autopilot, whose `autopilot.when` names approval.
fn wants_off(co: &Co) -> bool { matches!(co.level, Level::Project(_)) && !is_on(co) && wanted(&words(co, "autopilot.when")) }
/// Is there one to look for (the keeper reads the board only then)?
pub fn any_off(socket: &str) -> bool { all(socket).iter().any(wants_off) }
/// Each project coordinator off autopilot is told of its repo's tasks that began to wait for approval.
pub fn off_tick(socket: &str, board: &[Obj]) {
    for co in all(socket).into_iter().filter(wants_off) { tell(&co, board); }
}
fn tell(co: &Co, board: &[Obj]) {
    let Some(c) = get(co) else { return };
    // Where none can run here, nothing is kept for later: it reads the board when one does.
    let can = startable(co, &c);
    let mut kick = false;
    let _ = change(co, |ap, c| {
        if ap.b("on") { return false; } // turned on meanwhile: its wake says it (events.rs)
        let new = fresh(co, ap, board);
        if new.is_empty() || !can { return true; }
        let mut q = c.arr("queue").to_vec();
        let lines: Vec<String> = new.iter().map(|t| format!("{} {}", name_of(t), what(t))).collect();
        // One such message in the queue at most: one not typed in yet takes the new ones in.
        if let Some(m) = q.iter_mut().find(|m| m.b(EVENT) && !crate::autopilot::wake::in_hand(m)) {
            let all: Vec<String> = strings(m.at("lines")).into_iter().chain(lines).collect();
            let t = text_of(&all);
            m["lines"] = json!(all); m["text"] = json!(t); m["said"] = json!(t);
        } else {
            let t = text_of(&lines);
            q.push(json!({ "id": crate::util::uuid(), "text": t, "said": t, EVENT: true, "lines": lines, "at": crate::clock::now() }));
        }
        c.put("queue", q); c.put("error", ""); c.put("stopped", false);
        kick = true;
        true
    });
    if kick { crate::coordinator::requests::kick(co); }
}
