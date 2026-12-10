//! `coordinator open`: the human taken to a coordinator's pane from a shell, started first when it is not running, with
//! nothing said to it.
use crate::common;
use common::pilot::drain;
use common::*;
use serde_json::{json, Value};
use std::cell::Cell;
use std::rc::Rc;
use sw::coordinator::{co::Co, look::{go_in, look}, requests::{send, stop}, state};
use sw::herdr::cli::{Fake, Ran};
use sw::json::*;

const OPEN: [&str; 4] = ["coordinator", "--project", "PROJ", "open"];
fn coord_world() -> World {
    let w = super::coord_world();
    sw::store::repos::repo_of(&w.root).unwrap(); // the board knows the repo
    w
}
fn main_of(args: &[&str]) -> i32 { sw::cli::main(args.iter().map(|s| s.to_string()).collect()) }
fn agents(w: &World) -> Vec<Value> { w.state().arr("panes").iter().filter(|p| p.at("agent").is_object()).cloned().collect() }
fn focus(w: &World) -> Vec<String> { w.state().arr("focus").iter().map(text).collect() }
fn pane(co: &Co) -> String { state::get(co).map(|c| c.t("pane")).unwrap_or_default() }
/// The world's herdr, where the background jobs asked for run while the command waits: at herdr's next `agent get`.
struct Meanwhile { inner: Rc<common::herdr::FakeHerdr>, busy: Cell<bool> }
impl Fake for Meanwhile {
    fn run(&self, args: &[String], input: &str) -> Ran {
        if !self.busy.get() && args.starts_with(&["agent".to_string(), "get".to_string()]) { self.busy.set(true); drain(); self.busy.set(false); }
        self.inner.run(args, input)
    }
    fn kids(&self, pid: i64) -> Vec<i64> { self.inner.kids(pid) }
    fn wired_to(&self, pid: i64, group: &[i64]) -> Option<bool> { self.inner.wired_to(pid, group) }
    fn kill(&self, pid: i64) { self.inner.kill(pid) }
}

#[test]
fn open_goes_to_a_project_coordinators_pane_with_nothing_said_to_it() {
    let w = coord_world();
    let p = Co::project(&w.socket, "proj");
    assert!(go_in(&p, -1).is_err(), "never started: asked for, and not waited for here"); drain();
    assert_eq!(agents(&w).iter().map(|a| a.at("agent").t("name")).collect::<Vec<_>>(), ["sw-coordinator-proj"]);
    assert_eq!(main_of(&OPEN), 0);
    assert_eq!(focus(&w), [format!("agent {}", pane(&p))], "its pane is in front");
    assert_eq!(main_of(&OPEN), 0);
    assert_eq!((agents(&w).len(), focus(&w).len()), (1, 2), "running: the same one, in front again");
    assert!(agents(&w)[0].at("agent").arr("prompts").is_empty(), "nothing was said to it");
    assert!(state::get(&p).unwrap().arr("queue").is_empty());
    assert!(state::get(&w.socket).is_none(), "the top-level Coordinator is left alone");
}

#[test]
fn open_starts_one_that_sleeps_waits_for_it_and_goes_in() {
    let w = coord_world();
    let p = Co::project(&w.socket, "proj");
    send(&w.root, "hello", false, "", &p).unwrap(); drain();
    // Its program exited by itself: the pane is still the one on record.
    w.patch(|st| { for x in st["panes"].as_array_mut().unwrap() { if x.at("agent").is_object() { x["agent"] = Value::Null; } } });
    assert_eq!((look(&p).state.as_str(), agents(&w).len()), ("exited", 0));
    sw::herdr::cli::set_fake(Some(Rc::new(Meanwhile { inner: w.fake.clone(), busy: Cell::new(false) })));
    let code = main_of(&OPEN);
    sw::herdr::cli::set_fake(Some(w.fake.clone()));
    assert_eq!(code, 0);
    assert_eq!(agents(&w).len(), 1);
    assert_eq!(focus(&w), [format!("agent {}", pane(&p))]);
    assert!(agents(&w)[0].at("agent").arr("prompts").is_empty(), "started again with nothing said to it");
    // Stopped by you: it starts again the same way.
    stop(&p).unwrap(); drain(); assert_eq!(agents(&w).len(), 0);
    assert!(go_in(&p, -1).is_err()); drain();
    assert_eq!(main_of(&OPEN), 0);
    assert_eq!(focus(&w).last().unwrap(), &format!("agent {}", pane(&p)));
    assert!(agents(&w)[0].at("agent").arr("prompts").is_empty());
}

#[test]
fn open_of_a_repo_the_board_does_not_know_fails_and_starts_nothing() {
    let w = coord_world();
    assert_eq!(main_of(&["coordinator", "--project", "nope", "open"]), 1);
    drain();
    assert!(agents(&w).is_empty() && focus(&w).is_empty());
}

#[test]
fn open_says_whose_chat_it_went_into() {
    let w = coord_world();
    let p = Co::project(&w.socket, "proj");
    assert!(go_in(&p, -1).is_err()); drain();
    let a = sw::cli::flags::parse(&OPEN.map(String::from));
    let (j, said) = sw::cli::tasks::command("coordinator", &a).unwrap();
    assert_eq!(said, "the proj coordinator is in front");
    assert_eq!(j.s("pane"), pane(&p));
}

#[test]
fn open_is_a_projects_only_and_without_one_nothing_is_started() {
    let w = coord_world();
    for (args, says) in [(&["coordinator", "open"][..], "needs a repo"), (&["coordinator", "open", "--machine"], "does not know --machine"), (&["coordinator", "open", "--project"], "needs a repo"), (&["coordinator", "--project", "", "open"], "needs a repo"), (&["coordinator", "--project=", "open"], "needs a repo"), (&["coordinator", "--project", " ", "open"], "needs a repo"), (&["coordinator", "--no-project", "open"], "needs a repo"), (&["coordinator", "--machine", "--project", "proj", "open"], "does not know --machine")] {
        let a = sw::cli::flags::parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let e = sw::cli::flags::refuse_unknown("coordinator", &a).and_then(|_| sw::cli::tasks::command("coordinator", &a).map(|_| ())).unwrap_err().msg;
        assert!(e.contains(says), "{args:?}: {e}");
    }
    assert!(sw::runner::JOBS.with(|j| j.borrow().is_empty()) && state::get(&w.socket).is_none() && agents(&w).is_empty());
}
