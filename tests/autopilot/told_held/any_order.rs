//! Whatever the order: random runs of task events, autopilot switched between waking for events and not (`quiet`: with
//! it off nothing is told, told/off.rs), turns and the keeper's looks, and every event the keeper could see is announced
//! exactly once, by the board's message or by a wake (coordinator/task_news.rs).
use super::super::told::{hello, its, keep, merged, said, set};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use std::collections::BTreeMap;
use sw::json::*;

thread_local! { static ARMED: std::cell::Cell<Option<(bool, u64)>> = const { std::cell::Cell::new(None) }; }
/// herdr as the test's own, but while it answers a look at an agent someone turns autopilot off or on (`ARMED`:
/// to what, and how many looks go by first).
pub struct Meanwhile(pub std::rc::Rc<dyn sw::herdr::cli::Fake>);
pub fn meanwhile(on: bool, skip: u64) { ARMED.with(|a| a.set(Some((on, skip)))); }
pub fn still_armed() -> bool { ARMED.with(|a| a.get().is_some()) }
impl sw::herdr::cli::Fake for Meanwhile {
    fn run(&self, args: &[String], input: &str) -> sw::herdr::cli::Ran {
        if args.windows(2).any(|a| a[0] == "agent" && a[1] == "get") { match ARMED.with(|a| a.take()) {
            Some((on, n)) if n > 0 => ARMED.with(|a| a.set(Some((on, n - 1)))),
            Some((true, _)) => { ok(&ON); }
            Some((false, _)) => { quiet(); }
            None => {}
        } }
        self.0.run(args, input)
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.0.kids(pid) }
    fn ask(&self, m: &str, p: &serde_json::Value) -> Result<serde_json::Value, sw::herdr::cli::HerdrError> { self.0.ask(m, p) }
    fn found(&self) -> bool { self.0.found() }
}
/// Off, then on waking for no event: the board tells every event (with autopilot off it would tell none: off.rs).
pub fn quiet() { ok(&["autopilot", "off", "--project", "proj"]); ok(&["autopilot", "on", "--project", "proj", "--autopilot.every", "none", "--autopilot.gap", "1m", "--autopilot.when", "none", "--autopilot.approve", "no"]); }
/// Does it wake for events (`ON`), or does the board tell them (`quiet`)?
pub fn waking(co: &sw::coordinator::co::Co) -> bool { record(co).at("once").s("autopilot.when") == "done stuck" }
pub const ON: [&str; 16] = ["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "1m", "--autopilot.when", "done stuck", "--autopilot.approve", "yes", "--autopilot.tasksAtOnce", "9"];

/// Always the same numbers for a seed.
struct Dice(u64);
impl Dice { fn roll(&mut self, n: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % n } }
type Count = BTreeMap<String, usize>;
fn one(c: &mut Count, k: &str) { *c.entry(k.into()).or_default() += 1; }

fn run(seed: u64) {
    let w = pilot_world();
    let co = proj(&w);
    let mut d = Dice(seed * 7919 + 1);
    hello(&w, &co);
    let inner = sw::herdr::cli::fake().unwrap();
    sw::herdr::cli::set_fake(Some(std::rc::Rc::new(Meanwhile(inner))));
    let on = || { ok(&ON); };
    let quota = |n: &str| { ok(&["set", "autopilot.wakesPerDay", n, "--project-coordinator", "proj"]); };
    quota("50");
    on();
    let add = |t: &str| sw::autopilot::add::add(&co, &w.root, t, Default::default(), &[], false).unwrap().task.t("id");
    let ids = [add("Aa"), add("Bb"), its(&w, &co, "Cc")];
    let mut piloted = true;
    let mut log: Vec<String> = vec![];
    let mut expected = Count::new();
    // Each wake's reasons, as last seen typed in.
    let mut wakes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let look = |wakes: &mut BTreeMap<String, Vec<String>>| {
        keep(&w);
        let r = record(&co);
        if r.at("wake").b("typedAt") { wakes.insert(r.at("wake").t("id"), r.at("wake").arr("reasons").iter().filter(|x| x.b("news")).map(|x| x.t("news")).collect()); }
    };
    let rest = |wakes: &mut BTreeMap<String, Vec<String>>| { for _ in 0..4 { end_turn(&w, &co); look(wakes); minutes(2); look(wakes); } };
    rest(&mut wakes);
    let mut state = ["", "", ""];
    let mut unseen = [false; 3];
    for _ in 0..22 {
        match d.roll(19) {
            0..=6 => {
                let i = d.roll(3) as usize;
                if state[i] == "done" { continue; }
                if unseen[i] { look(&mut wakes); unseen = [false; 3]; } // two changes between looks are one to the keeper
                let to = ["approval", "asks", "failed", "working", "done"][d.roll(5) as usize];
                if to == state[i] { continue; }
                if to == "done" { merged(&ids[i]); } else { set(&ids[i], json!({ "stage": to, "kind": "question" })); }
                let words = match to { "approval" => "is ready to approve", "asks" => "needs the human", "failed" => "failed", "done" => "is merged", _ => "" };
                if !words.is_empty() { one(&mut expected, &format!("({}) {words}", ["Aa", "Bb", "Cc"][i])); }
                state[i] = to; unseen[i] = true;
                log.push(format!("{i}:{to}"));
            }
            7 => { ARMED.with(|a| a.set(None)); piloted = waking(&co); if piloted { quiet(); } else { on(); } piloted = !piloted; log.push(format!("autopilot {piloted}")); }
            8 => { busy(&w, &co); log.push("busy".into()); }
            9 => { end_turn(&w, &co); log.push("end".into()); }
            10 => { minutes(2); log.push("2m".into()); }
            11 => { quota("1"); log.push("quota 1".into()); }
            12 => { quota("50"); log.push("quota 50".into()); }
            13 | 14 => { piloted = waking(&co); let n = d.roll(4); meanwhile(!piloted, n); log.push(format!("meanwhile {} {n}", !piloted)); }
            15..=17 => { // in one look of the keeper: after autopilot's, a task goes on and autopilot is switched
                let snap = sw::autopilot::limits::board_tasks();
                sw::autopilot::tick::autopilot_tick_on(&w.socket, &snap, sw::clock::now());
                unseen = [false; 3];
                let i = d.roll(3) as usize;
                if state[i] != "done" {
                    let to = if state[i] == "approval" { "done" } else { "approval" };
                    if to == "done" { merged(&ids[i]); } else { set(&ids[i], json!({ "stage": to })); }
                    one(&mut expected, &format!("({}) {}", ["Aa", "Bb", "Cc"][i], if to == "done" { "is merged" } else { "is ready to approve" }));
                    state[i] = to; unseen[i] = true;
                }
                if d.roll(2) == 0 { if waking(&co) { quiet(); } else { on(); } }
                sw::coordinator::task_news::news_tick(&w.socket, &snap);
                log.push(format!("within {i}:{}", state[i]));
            }
            _ => { look(&mut wakes); unseen = [false; 3]; log.push("look".into()); }
        }
        if d.roll(2) == 0 { look(&mut wakes); unseen = [false; 3]; log.push("look".into()); }
    }
    look(&mut wakes);
    ARMED.with(|a| a.set(None));
    rest(&mut wakes);
    let mut told = Count::new();
    for p in said(&w, &co) { assert!(!p.contains(" more."), "seed {seed}: more than one message holds: {p}"); for part in super::as_then(p.lines().next().unwrap()).split("; ") { one(&mut told, part[part.find('(').unwrap()..].trim_end_matches('.')); } }
    for r in wakes.values().flatten() { one(&mut told, &r[r.find('(').unwrap()..]); }
    assert_eq!(told, expected, "seed {seed}: {log:?}\n{:?}\n{wakes:?}\n{:?}", prompts_of(&w, &co), record(&co).at("pending"));
}
fn runs(from: u64) { let bad: Vec<u64> = (from..from + 15).filter(|s| std::panic::catch_unwind(|| run(*s)).is_err()).collect(); assert!(bad.is_empty(), "seeds {bad:?}"); }
#[test]
fn every_event_is_announced_exactly_once_in_any_order_first_seeds() { runs(0); }
#[test]
fn every_event_is_announced_exactly_once_in_any_order_more_seeds() { runs(15); }
