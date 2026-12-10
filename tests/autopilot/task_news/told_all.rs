//! Announcements, reminders and what waits for you, as one family (docs/task-news.md, docs/silent.md): what is said of a
//! task is said as it stands when it is sent (an event it has gone on from in the past, with where it stands now); a
//! reminder is never lost, early or of a task that waits for you; each event is announced once, by name, also while herdr
//! is being given a message. What counts is what herdr accepted, word for word, never what the board wrote down of it.
use super::super::told::{hello, its, merged, ready, set};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use sw::coordinator::co::Co;
use sw::herdr::cli::{Fake, HerdrError, Ran};
use sw::json::*;

/// What happens around the next message given to herdr: before herdr has it, what herdr answers ("" it takes it; "timeout"
/// it took it and does not say so; "lost": it did not, and says timeout; another error: it did not), and between its taking it and its answer.
type Act = Box<dyn FnOnce()>;
thread_local! {
    static NEXT: RefCell<Option<(Act, &'static str, Act)>> = const { RefCell::new(None) };
    static TAKEN: RefCell<Vec<Took>> = const { RefCell::new(vec![]) };
    /// What happens while herdr answers a look at an agent (`agent get`), and how many looks go by first.
    static ASKED: RefCell<Option<(usize, Act)>> = const { RefCell::new(None) };
    /// How much time went by, whatever the machine's clock was set to (ms).
    static ELAPSED: Cell<i64> = const { Cell::new(0) };
    /// No agent can be started.
    static DOWN: Cell<bool> = const { Cell::new(false) };
    /// The turns its agent had finished when the last message went in.
    static TURNS: RefCell<serde_json::Value> = const { RefCell::new(serde_json::Value::Null) };
}
/// One message herdr accepted: its words, when, and where each task stood as the board sent it.
#[derive(Clone, Debug)]
struct Took { words: String, at: i64, sure: bool, stood: BTreeMap<String, String> }
struct Around(Rc<dyn Fake>);
fn refuse(code: &str) -> Ran { Ran { status: 1, stdout: String::new(), stderr: format!("{}\n", json!({ "id": "fake", "error": { "code": code, "message": "no" } })) } }
impl Fake for Around {
    fn run(&self, args: &[String], input: &str) -> Ran {
        if DOWN.with(|d| d.get()) && args.windows(2).any(|a| a[0] == "agent" && a[1] == "start") { return refuse("failed"); }
        if args.windows(2).any(|a| a[0] == "agent" && a[1] == "get") { match ASKED.with(|a| a.borrow_mut().take()) {
            Some((0, act)) => act(),
            Some((n, act)) => ASKED.with(|a| *a.borrow_mut() = Some((n - 1, act))),
            None => {}
        } }
        let Some(at) = args.windows(2).position(|a| a[0] == "agent" && a[1] == "prompt") else { return self.0.run(args, input) };
        // Read as the board sends it: what happens within the call (`before`) is later than that.
        let stood = sw::store::tasks::list(Default::default()).iter().map(|t| (tag(t.s("id")), event_at(t).to_string())).collect();
        let took = |r: &Ran, sure: bool| if r.status == 0 { TAKEN.with(|t| t.borrow_mut().push(Took { words: args[at + 3].clone(), at: elapsed(), sure, stood })) };
        let mut get = args.to_vec(); get[at + 1] = "get".into(); get.truncate(at + 3);
        let turns = serde_json::from_str::<serde_json::Value>(&self.0.run(&get, "").stdout).map(|v| v.at("result").at("agent").at("completion_seq").clone()).unwrap_or_default();
        TURNS.with(|t| *t.borrow_mut() = turns);
        let Some((before, answer, after)) = NEXT.with(|n| n.borrow_mut().take()) else { let r = self.0.run(args, input); took(&r, true); return r };
        before();
        if answer == "lost" { after(); return refuse("timeout"); }
        if !["", "timeout"].contains(&answer) { after(); return refuse(answer); }
        let r = self.0.run(args, input);
        took(&r, answer.is_empty());
        after();
        if answer.is_empty() || r.status != 0 { r } else { refuse(answer) }
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.0.kids(pid) }
    fn ask(&self, m: &str, p: &serde_json::Value) -> Result<serde_json::Value, HerdrError> { self.0.ask(m, p) }
    fn found(&self) -> bool { self.0.found() }
}
fn asked(skip: usize, act: impl FnOnce() + 'static) { ASKED.with(|a| *a.borrow_mut() = Some((skip, Box::new(act)))); }
fn elapsed() -> i64 { ELAPSED.with(|e| e.get()) }
/// Time goes by, or (below 0) the machine's clock is set back.
fn minutes(n: i64) { if n > 0 { ELAPSED.with(|e| e.set(e.get() + n * 60_000)); } common::pilot::minutes(n); }
fn accepted() -> Vec<String> { TAKEN.with(|t| t.borrow().iter().map(|x| x.words.clone()).collect()) }
fn around(before: impl FnOnce() + 'static, answer: &'static str, after: impl FnOnce() + 'static) { NEXT.with(|n| *n.borrow_mut() = Some((Box::new(before), answer, Box::new(after)))); }
fn tag(id: &str) -> String { sw::store::keys::say_id(id, &sw::store::keys::repo_keys()) }
/// What a task is now, of what is announced.
fn event_at(t: &Obj) -> &'static str {
    match t.s("stage") { "approval" => "is ready to approve", "asks" if t.s("kind") == "other" => "waits for someone else", "asks" => "needs the human", "failed" => "failed", "done" => "is merged", _ => "" }
}

const ON: [&str; 18] = ["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "1m", "--autopilot.when", "done stuck", "--autopilot.approve", "yes", "--autopilot.tasksAtOnce", "20", "--autopilot.tasksPerDay", "20"];
/// Autopilot stops waking for events: off, then on again waking for nothing (with it off, the board would tell nothing:
/// told/off.rs), so that every event is the board's to tell, as when no wake can go out.
fn stop_waking() { really_off(); ok(&QUIET); }
/// Off: the board tells it nothing more.
fn really_off() { ok(&["autopilot", "off", "--project", "proj"]); }
/// Does its autopilot wake for events (`ON`), or only let the board tell them (`stop_waking`, `QUIET`)?
fn waking(co: &Co) -> bool { record(co).at("once").b("autopilot.when") && record(co).at("once").s("autopilot.when") != "none" }
/// On again, waking for no event: the board tells them all.
const QUIET: [&str; 10] = ["autopilot", "on", "--project", "proj", "--autopilot.when", "none", "--autopilot.every", "none", "--autopilot.approve", "no"];
/// From waking for events to the board telling them, or back, by way of off.
fn switch(co: &Co) { let to: &[&str] = if waking(co) { &QUIET } else { &ON }; really_off(); ok(to); }
// The keeper's tick, one part at a time; never one within another (its lock, keeper.rs).
thread_local! { static TICKING: Cell<bool> = const { Cell::new(false) }; }
fn ticking(f: impl FnOnce()) { if TICKING.with(|t| t.replace(true)) { return; } f(); TICKING.with(|t| t.set(false)); }
fn pilot(socket: &str) { ticking(|| sw::autopilot::tick::autopilot_tick_on(socket, &sw::autopilot::limits::board_tasks(), sw::clock::now())); }
fn silent(socket: &str) { ticking(|| sw::silent::tick(socket, &sw::autopilot::limits::board_tasks(), sw::clock::now())); }
fn pumps(socket: &str) { for co in sw::coordinator::state::all(socket) { sw::coordinator::pump::tick(&co); } drain(); }
/// Its look at the board, without its pumps.
fn look(socket: &str) { ticking(|| { let tasks = sw::autopilot::limits::board_tasks(); sw::autopilot::tick::autopilot_tick_on(socket, &tasks, sw::clock::now()); sw::coordinator::task_news::news_tick(socket, &tasks); }); }
fn keep(w: &World) { look(&w.socket); silent(&w.socket); pumps(&w.socket); }
fn rest(w: &World, co: &Co) { for _ in 0..4 { end_turn(w, co); keep(w); minutes(2); keep(w); } }
/// Is its program there? One that is gone takes no turn.
fn alive(w: &World, co: &Co) -> bool { let pane = pane_of(co); w.fake.st.borrow().arr("panes").iter().any(|p| p.s("pane_id") == pane && p.at("agent").is_object()) }
fn end_turn(w: &World, co: &Co) { if alive(w, co) { common::pilot::end_turn(w, co); } }
fn busy(w: &World, co: &Co) { if alive(w, co) { common::pilot::busy(w, co); } }
/// Its program sits at its prompt: what was typed in started no turn.
fn untaken(w: &World, co: &Co) {
    let (pane, seq) = (pane_of(co), TURNS.with(|t| t.borrow().clone()));
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane && p["agent"].is_object() { p["agent"]["status"] = json!("idle"); p["agent"]["completion"] = seq.clone(); } } });
}
/// Its program is gone and cannot be started, until `up`.
fn down(w: &World, co: &Co) {
    let pane = pane_of(co);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"] = json!(null); } } });
    DOWN.with(|d| d.set(true));
}
fn up() { DOWN.with(|d| d.set(false)); }
/// Blocked by its agent with a reason only you can settle.
fn blocked(id: &str, motif: &str) -> bool { sw::actions::filing::report(id, sw::actions::filing::Report { state: "blocked".into(), motif: Some(motif.into()), msg: "The key?".into(), own: "agent", ..Default::default() }).is_ok() }
/// A coordinator that said hello and is on autopilot, its wake of turning on answered.
fn piloted() -> (World, Co) {
    let w = pilot_world();
    let co = proj(&w);
    unsafe { std::env::set_var("HERDR_PROJECTS_SUBMIT_MS", "0") }; // enter is pressed again without a wait
    w.script(json!({ "coordinator": vec![json!({ "said": "Noted." }); 300] })); // its conversation is saved, as a real one's
    NEXT.with(|n| *n.borrow_mut() = None);
    ASKED.with(|a| *a.borrow_mut() = None);
    ELAPSED.with(|e| e.set(0));
    TICKING.with(|t| t.set(false));
    TAKEN.with(|t| t.borrow_mut().clear());
    up();
    let inner = sw::herdr::cli::fake().unwrap();
    sw::herdr::cli::set_fake(Some(Rc::new(Around(inner))));
    hello(&w, &co);
    ok(&ON);
    rest(&w, &co);
    (w, co)
}
/// The same, its autopilot waking for nothing: every event is the board's to tell (autopilot off, none would be).
fn unpiloted() -> (World, Co) { let (w, co) = piloted(); stop_waking(); rest(&w, &co); (w, co) }
/// A task of its own to look after.
fn own(w: &World, co: &Co, title: &str) -> String { sw::autopilot::add::add(co, &w.root, title, Default::default(), &[], false).unwrap().task.t("id") }

/// One event named in a message: of which task, which event, whether it is said in the past, and in a reminder.
#[derive(Clone, Debug)]
struct Named { tag: String, event: String, past: Option<String>, again: bool }
fn named(message: &str) -> Vec<Named> {
    let line = message.lines().next().unwrap_or("");
    let again = line.starts_with("Board: no turn");
    let parts: Vec<String> = if let Some(x) = line.strip_prefix("Autopilot: ") { x.replace(", now ", "\u{1}").split(", ").map(|p| p.replace('\u{1}', ", now ")).collect() }
        else if again { line.split_once("Still waiting for you: ").map(|x| x.1).unwrap_or("").split("; ").map(String::from).collect() }
        else if let Some(x) = line.strip_prefix("Board: ") { x.trim_end_matches('.').split("; ").map(String::from).collect() } else { vec![] };
    parts.iter().filter_map(|p| {
        let (tag, words) = p.split_once(' ')?;
        if !tag.starts_with("PRJ-") { return None; }
        let (words, now) = match words.split_once(", now ") { Some((a, b)) => (a, Some(b.to_string())), None => (words, None) };
        let event = match words.rsplit(") ").next().unwrap() { "has a question" | "had a question" | "needed the human" => "needs the human", "is stuck" | "was stuck" => "failed", "finished" | "was merged" => "is merged", "was ready to approve" => "is ready to approve", "waited for someone else" => "waits for someone else", x => x };
        Some(Named { tag: tag.into(), event: event.into(), past: now, again })
    }).collect()
}
fn all_named() -> Vec<Named> { accepted().iter().flat_map(|m| named(m)).collect() }
/// How often an event of a task was announced (reminders left out).
fn count(id: &str, event: &str) -> usize { all_named().iter().filter(|n| !n.again && n.tag == tag(id) && n.event == event).count() }
fn again(id: &str) -> usize { all_named().iter().filter(|n| n.again && n.tag == tag(id)).count() }

/// Cases a and b: what a reminder may say and when, whatever else happens.
mod reminders;
/// Cases c and d: autopilot switched, and answers that say nothing, while a message goes in. Cases e and f: every event named.
mod doubts;
/// Found by a review.
mod reviewed;
/// Random runs.
mod any_moment;
