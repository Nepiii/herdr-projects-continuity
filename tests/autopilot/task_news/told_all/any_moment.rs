//! Random runs of task events, blocks with a reason, starts that fail, the clock, autopilot switched between waking for
//! events and not (off, nothing is told: told/off.rs), the coordinator's turns, messages of yours and each part of the
//! keeper's tick, also around a message given to herdr. Whatever the order:
//! 1. what a message says of a task is so when it is sent, or said in the past with where it stands; no reminder names a
//!    task that waits for you;
//! 2. no reminder comes before its time or more than twice, `needs you` never before 45 minutes; and an approval that
//!    waits is reminded at 15 and 30 minutes, then needs you at 45, whatever happened before and meanwhile;
//! 3. each event is announced once, by name, whether you were told of it (`needs you`) or not: exactly once with an answer
//!    of herdr, and besides only where herdr answered `timeout` and had it after all.
use super::*;
use proptest::prelude::*;

#[derive(Clone, Copy, Debug)]
enum Step { Stage(usize, &'static str), Blocked(usize, &'static str), Switch, Yours, Pilot, News, Silent, Pumps }
#[derive(Clone, Debug)]
enum Op { One(Step), Again(usize), Busy, End, Untaken, Minutes(i64), Down, Up, Quota(&'static str), Keep, Around(Vec<Step>, &'static str, Vec<Step>), Asked(usize, Vec<Step>) }
const TASKS: usize = 6;
fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        6 => (0..TASKS, prop::sample::select(vec!["approval", "approval", "asks", "failed", "working", "done"])).prop_map(|(i, s)| Step::Stage(i, s)),
        2 => (0..TASKS, prop::sample::select(vec!["acces", "irreversible", "client"])).prop_map(|(i, m)| Step::Blocked(i, m)),
        2 => Just(Step::Switch), 1 => Just(Step::Yours), 1 => Just(Step::Pilot), 1 => Just(Step::News), 1 => Just(Step::Silent), 1 => Just(Step::Pumps),
    ]
}
/// While a message is given to herdr no other pump runs.
fn within() -> impl Strategy<Value = Vec<Step>> { prop::collection::vec(step().prop_map(|s| if matches!(s, Step::Pumps) { Step::News } else { s }), 0..4) }
fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        9 => step().prop_map(Op::One), 2 => (0..TASKS).prop_map(Op::Again),
        2 => Just(Op::Busy), 3 => Just(Op::End), 4 => Just(Op::Untaken), 6 => prop::sample::select(vec![1, 2, 14, 15, 16, 100, -1, -60, -300]).prop_map(Op::Minutes),
        2 => Just(Op::Down), 2 => Just(Op::Up), 1 => prop::sample::select(vec!["1", "50"]).prop_map(Op::Quota), 9 => Just(Op::Keep),
        2 => (0..3usize, within()).prop_map(|(n, s)| Op::Asked(n, s)),
        3 => (within(), prop::sample::select(vec!["", "", "", "timeout", "lost", "agent_blocked", "failed"]), within()).prop_map(|(b, a, c)| Op::Around(b, a, c)),
    ]
}
type Count = BTreeMap<(String, String), usize>;
/// The tasks, what was to be announced of them and when it last happened, and what you were told (`needs you`).
struct Sim { w: World, co: Co, ids: Vec<String>, due: RefCell<Count>, at: RefCell<BTreeMap<(String, String), i64>>, flagged: RefCell<std::collections::BTreeSet<String>>, checked: Cell<usize> }
impl Sim {
    fn go(&self, id: &str, f: impl FnOnce()) {
        let was = event_at(&task(id));
        f();
        let is = event_at(&task(id));
        if is.is_empty() || is == was { return; }
        let k = (tag(id), is.to_string());
        *self.due.borrow_mut().entry(k.clone()).or_default() += 1;
        self.at.borrow_mut().insert(k, elapsed());
    }
    fn step(&self, s: Step) {
        let so = &self.w.socket;
        match s {
            Step::Stage(i, to) => { let id = &self.ids[i]; let t = task(id); if t.s("stage") != "done" && t.s("stage") != to { self.go(id, || if to == "done" { merged(id) } else { set(id, json!({ "stage": to, "kind": "question" })) }) } }
            Step::Blocked(i, m) => { let id = &self.ids[i]; if !["done", "asks"].contains(&task(id).s("stage")) { self.go(id, || { blocked(id, m); }) } }
            Step::Switch => switch(&self.co),
            Step::Yours => { let _ = sw::coordinator::requests::send(&self.w.root, "hi", false, "", self.co.clone()); }
            Step::Pilot => pilot(so),
            Step::News => look(so), // autopilot looks first, at the same snapshot (keeper.rs)
            Step::Silent => silent(so), Step::Pumps => pumps(so),
        }
        self.told_you();
    }
    /// What you are told of now, the silent look just done.
    fn told_you(&self) {
        let mut seen = self.flagged.borrow_mut();
        for id in &self.ids {
            let t = task(id);
            if !sw::silent::flagged(&t) { seen.remove(id); continue; }
            if !seen.insert(id.clone()) { continue; }
            let k = (tag(id), event_at(&t).to_string());
            let at = self.at.borrow().get(&k).copied().unwrap_or(0);
            assert!(elapsed() - at >= 45 * 60_000, "needs you after {} min: {k:?}", (elapsed() - at) / 60_000);
        }
    }
    fn keep(&self) { for s in [Step::Pilot, Step::News, Step::Silent, Step::Pumps] { self.step(s); } self.so(); }
    /// Invariants 1 and 2 of what went in since: so when sent, and no reminder early or of a task that waits for you.
    fn so(&self) {
        let all = TAKEN.with(|t| t.borrow().clone());
        reminded_in_time(&all);
        for (i, m) in all.iter().enumerate().skip(self.checked.get()) {
            for n in named(&m.words) {
                let stood = m.stood.get(&n.tag).cloned().unwrap_or_default();
                match &n.past {
                    None => assert!(stood == n.event || n.event == "is merged", "it stood at {stood:?}: {}", m.words),
                    Some(now) => assert!(n.event != stood && (now == &stood || stood.is_empty()), "it stood at {stood:?}: {}", m.words),
                }
                if !n.again { continue; }
                assert!(!["needs the human", "waits for someone else"].contains(&stood.as_str()), "a reminder of one that waits for you: {}", m.words);
            }
        }
        self.checked.set(all.len());
    }
}
/// Each announcement is a wait of its own, reminded twice at most and never within 15 minutes of when it was last said: a
/// reminder names no one of them, so it is taken to be of the one that has waited longest.
fn reminded_in_time(all: &[Took]) {
    let mut waits: BTreeMap<(String, String), Vec<(i64, usize)>> = BTreeMap::new();
    for m in all {
        for n in named(&m.words) {
            let list = waits.entry((n.tag.clone(), n.event.clone())).or_default();
            if !n.again { list.push((m.at, 0)); continue; }
            let of = list.iter_mut().filter(|(at, told)| *told < 2 && m.at - at >= 15 * 60_000).min_by_key(|x| x.0);
            let Some(of) = of else { panic!("a reminder of no wait that is due at minute {}: {} {list:?}", m.at / 60_000, m.words) };
            *of = (m.at, of.1 + 1);
        }
    }
}
#[test]
fn early_reminders_of_two_approvals_are_refused() {
    let at = |m: i64, words: &str| Took { words: words.into(), at: m * 60_000, sure: true, stood: BTreeMap::new() };
    let (said, again) = ("Board: PRJ-1 (A) is ready to approve.", "Board: no turn from you for 15m. Still waiting for you: PRJ-1 (A) is ready to approve");
    let refused = |v: Vec<Took>| std::panic::catch_unwind(|| reminded_in_time(&v)).is_err();
    assert!(refused(vec![at(0, said), at(1, said), at(2, again), at(3, again), at(4, again)]));
    assert!(refused(vec![at(0, said), at(1, said), at(15, again), at(16, again), at(30, again), at(31, again), at(46, again)]));
    assert!(!refused(vec![at(0, said), at(1, said), at(15, again), at(16, again), at(30, again), at(31, again)]));
}
fn run(ops: Vec<Op>) {
    let (w, co) = piloted();
    let ids: Vec<String> = (0..TASKS).map(|n| if n % 3 == 0 { its(&w, &co, &format!("T{n}")) } else { own(&w, &co, &format!("T{n}")) }).collect();
    let more: Vec<String> = ["Due", "Noise", "Again", "Last"].iter().map(|t| its(&w, &co, t)).collect();
    keep(&w); rest(&w, &co);
    ok(&["set", "autopilot.wakesPerDay", "50", "--project-coordinator", "proj"]);
    let s = Rc::new(Sim { w, co: co.clone(), ids: ids.iter().chain(&more).cloned().collect(), due: Default::default(), at: Default::default(), flagged: Default::default(), checked: Cell::new(0) });
    for op in ops {
        match op {
            Op::One(x) => s.step(x),
            Op::Again(i) => { busy(&s.w, &co); for to in ["approval", "working", "approval"] { s.step(Step::Stage(i, to)); s.step(Step::Pilot); s.step(Step::News); } }
            Op::Busy => busy(&s.w, &co), Op::End => end_turn(&s.w, &co), Op::Untaken => untaken(&s.w, &co),
            Op::Minutes(n) => minutes(n), Op::Down => down(&s.w, &co), Op::Up => up(),
            Op::Quota(n) => { ok(&["set", "autopilot.wakesPerDay", n, "--project-coordinator", "proj"]); }
            Op::Keep => s.keep(),
            Op::Asked(n, x) => { let s1 = s.clone(); asked(n, move || for x in x { s1.step(x) }); }
            Op::Around(b, answer, a) => { let (s1, s2) = (s.clone(), s.clone()); around(move || for x in b { s1.step(x) }, answer, move || for x in a { s2.step(x) }); }
        }
        s.so();
    }
    NEXT.with(|n| *n.borrow_mut() = None);
    ASKED.with(|a| *a.borrow_mut() = None);
    up();
    let settle = || { for _ in 0..3 { for _ in 0..4 { end_turn(&s.w, &co); s.keep(); minutes(2); s.keep(); } minutes(16); } };
    // Invariant 3: the coordinator takes its turns; what a failed try holds goes in with the next event.
    settle();
    s.go(&more[3], || ready(&more[3]));
    s.keep();
    settle();
    // Invariant 2: one approval waits, with other events meanwhile.
    let due = &more[0];
    s.go(due, || ready(due));
    let start = elapsed();
    let pass = || { s.keep(); untaken(&s.w, &co); s.keep(); untaken(&s.w, &co); };
    pass(); // a wake's gap
    for id in &more[1..3] { minutes(1); s.go(id, || ready(id)); pass(); }
    assert_eq!((count(due, "is ready to approve"), again(due)), (1, 0), "{:?}", accepted());
    let to = |m: i64| { while elapsed() - start < m * 60_000 { minutes(1); pass(); } };
    to(14); minutes(-60); pass(); // the machine's clock set back
    to(16); assert_eq!(again(due), 1, "at 15 minutes: {:?}", accepted());
    to(31); assert_eq!(again(due), 2, "at 30 minutes: {:?}", accepted());
    to(46); assert!(sw::silent::flagged(&task(due)) && again(due) == 2, "at 45 minutes: {:?}", accepted());
    settle();
    let all = all_named();
    let sure: Vec<Named> = TAKEN.with(|t| t.borrow().iter().filter(|x| x.sure).flat_map(|x| named(&x.words)).collect());
    let at = |k: &(String, String)| sure.iter().filter(|n| !n.again && n.tag == k.0 && n.event == k.1).count();
    for (k, due) in s.due.borrow().iter() {
        let once = at(k);
        assert!(once == *due, "announced {once} of {due}: {k:?} {:#?}\n{:#?}", accepted(), sw::coordinator::state::get(&co).map(|c| (c.at("queue").clone(), c.at("news").clone(), c.at("silent").clone(), c.t("error"))));
    }
    for n in &all { assert!(s.due.borrow().contains_key(&(n.tag.clone(), n.event.clone())), "never happened: {n:?}"); }
}
/// Each known case is a run the property tells apart from a right one (red on the board of before).
#[test]
fn the_known_cases_are_runs_of_the_property() {
    use Op::*;
    let (stage, look) = (|i, to| One(Step::Stage(i, to)), || One(Step::News));
    let cases: Vec<(&str, Vec<Op>)> = vec![
        ("a", vec![One(Step::Switch), End, Keep, Down, stage(0, "approval"), stage(3, "approval"), Keep, Keep, Up, Minutes(15), look(), One(Step::Silent), One(Step::Blocked(0, "acces")), Keep, Keep]),
        ("b", vec![One(Step::Switch), End, Keep, Down, stage(0, "approval"), Keep, Minutes(1), stage(1, "approval"), Keep, Minutes(1), stage(2, "approval"), Keep, Minutes(16), Keep]),
        ("c off", vec![Minutes(2), Around(vec![], "lost", vec![Step::Switch]), stage(1, "approval"), Keep]),
        ("c on", vec![Minutes(2), Around(vec![], "lost", vec![]), stage(1, "approval"), Keep]),
        ("d", vec![Minutes(2), Around(vec![], "", vec![Step::Switch]), stage(1, "approval"), Keep]),
        ("e", vec![Again(1), End, Minutes(2), Keep]),
        ("f", vec![One(Step::Switch), End, Keep, Busy].into_iter().chain(["approval", "failed"].into_iter().flat_map(|to| (0..TASKS).map(move |i| One(Step::Stage(i, to))).chain([One(Step::News)]))).chain([End, Keep]).collect()),
    ];
    let red: Vec<&str> = cases.into_iter().filter(|(_, ops)| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(ops.clone()))).is_err()).map(|c| c.0).collect();
    assert!(red.is_empty(), "red: {red:?}");
}
/// The same few runs each time in the check. A long pass, by hand: `PROPTEST_CASES=40 TOLD_ALL_SEED=100 npm run check --
/// --fresh hold_in_any_order`. A failure says its seed and the shortest run that fails.
fn runs(seed: u64, name: &'static str) {
    let cases = std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(4);
    let first = seed;
    let seed = seed + std::env::var("TOLD_ALL_SEED").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    let mut bytes = [0u8; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    let config = ProptestConfig { cases, failure_persistence: None, test_name: Some(name), source_file: Some(file!()), max_shrink_iters: 40, ..ProptestConfig::default() };
    let rng = proptest::test_runner::TestRng::from_seed(proptest::test_runner::RngAlgorithm::ChaCha, &bytes);
    let mut t = proptest::test_runner::TestRunner::new_with_rng(config, rng);
    if let Err(e) = t.run(&prop::collection::vec(op(), 1..45), |ops| { run(ops); Ok(()) }) { panic!("seed {seed} (TOLD_ALL_SEED {}), {cases} cases: {e}", seed - first); }
}
#[test]
fn announcements_and_reminders_hold_in_any_order_first_runs() { runs(1, "first"); }
#[test]
fn announcements_and_reminders_hold_in_any_order_more_runs() { runs(2, "more"); }
#[test]
fn announcements_and_reminders_hold_in_any_order_other_runs() { runs(3, "other"); }
