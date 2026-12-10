//! A task that waits, whose agent has been at rest for `agents.sleepAfter`, has its agent closed: its space closes, its
//! worktree, branch and saved conversation stay, and its row says since when it sleeps. Only when nothing else runs in
//! its space, and never with `none`. Whatever talks to it wakes it first, in the same conversation (sleep/wake.rs).
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use sw::json::*;

/// What wakes it: your reply, the watcher's `tell`, Ctrl+Y, Ctrl+L, a review sent back.
mod wake;
/// The other waits: a chat, your yes to merge, tasks it goes on after; and an archive.
mod waits;
/// What happens meanwhile: a plan's wait, a turn while it is looked at, a report while it wakes, a start that fails.
mod meanwhile;

pub const HOUR: i64 = 3600000;
fn line(file: &Path, o: Value) { use std::io::Write; let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap(); writeln!(f, "{o}").unwrap(); }
fn says(file: &Path, at: i64, role: &str, text: &str) {
    let o = if role == "user" { json!({ "type": "user", "uuid": format!("u{at}"), "timestamp": sw::clock::iso(at), "message": { "role": "user", "content": text } }) }
        else { json!({ "type": "assistant", "uuid": format!("a{at}"), "timestamp": sw::clock::iso(at), "message": { "id": format!("msg_{at}"), "role": "assistant", "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] } }) };
    line(file, o);
}
pub fn pane(w: &World, id: &str, f: impl FnOnce(&mut Value)) { w.patch(|s| { let p = s["panes"].as_array_mut().unwrap().iter_mut().find(|p| p.s("pane_id") == id).unwrap(); f(p); }); }
pub fn sleep_after(v: &str) { sw::store::settings::change::set_value("agents.sleepAfter", &json!(v), &sw::store::settings::lookup::Scope::you()).unwrap(); }
/// One look of the sleep pass, as the housekeeping pass makes it.
pub fn pass(w: &World) { sw::sleep::pass::sleep_pass(&sw::store::tasks::list(Default::default()), &w.socket); }
/// Two looks, `ms` apart: the first sees its agent at rest, the second how long it has been.
pub fn rest_for(w: &World, ms: i64) { pass(w); sw::clock::advance(ms); pass(w); }
pub fn open(w: &World, ws: &str) -> bool { w.state().arr("workspaces").iter().any(|x| x.s("workspace_id") == ws) }

/// Its conversation saved where claude keeps it, as `s1`, so it can be opened again (`--resume s1`).
pub fn saved(id: &str) -> PathBuf {
    let file = sw::agents::homes::claude_home().join("projects").join(format!("task-{}", id.replace('/', "-"))).join("s1.jsonl");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    says(&file, sw::clock::now() - 60000, "user", "Go on.");
    sw::store::tasks::update(id, |t| { t.put("session", "s1"); Ok(sw::store::tasks::Change::Write) }).unwrap();
    file
}
/// A task in a repo whose agent asked a question (`kind`) and ended its turn: it waits, its agent at rest.
pub fn waiting(w: &World, kind: &str) -> (String, PathBuf) { waiting_with(w, kind, "") }
/// The same, with the answer its agent suggests (`--suggest`).
pub fn waiting_with(w: &World, kind: &str, suggest: &str) -> (String, PathBuf) {
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add(&format!("Ask {kind}"));
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    sw::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
    // its conversation, saved where claude keeps it, so it can be opened again (`--resume s1`)
    let file = sw::agents::homes::claude_home().join("projects").join(format!("task-{}", id.replace('/', "-"))).join("s1.jsonl");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    says(&file, sw::clock::now() - 60000, "user", "Go on.");
    let motif = match kind { "permission" => "irreversible", "auth" => "acces", "other" => "message-tiers", _ => "regle-metier" };
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), motif: Some(motif.into()), kind: kind.into(), msg: "Which format?".into(), suggest: suggest.into(), own: "agent", ..Default::default() }).unwrap();
    says(&file, task(&id).at("blocked").i("at") + 1, "assistant", "Which format?");
    let p = task(&id).at("link").t("pane");
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!("done"); x["agent"]["seq"] = json!(seq); x["agent"]["completion"] = json!(seq); } } });
    on_pane(w, &p);
    sw::turn::turn_ended(&id, "agent", "tok", 0, &[json!({ "session_id": "s1", "transcript_path": file.display().to_string() }).to_string()]);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("kind")), ("asks", kind), "{}", t.at("failure"));
    assert!(sw::delegate::resumable(&t), "{t:?}");
    (id, file)
}

#[test]
fn a_waiting_agent_at_rest_an_hour_is_closed_its_work_kept_and_its_row_says_so() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let (id, _) = waiting(&w, "question");
    let t = task(&id);
    let ws = t.at("link").t("workspace");
    // at rest, but not for an hour yet
    rest_for(&w, HOUR - 60000);
    assert!(!task(&id).b("asleep") && open(&w, &ws));
    sw::clock::advance(120000);
    pass(&w);
    let c = task(&id);
    assert!(c.b("asleep") && !open(&w, &ws), "{c:?}");
    assert!(Path::new(t.s("worktree")).exists() && git(&w.root, &["branch", "--list", t.s("branch")]).contains(t.s("branch")));
    assert_eq!((c.s("stage"), c.s("session")), ("asks", t.s("session")), "its wait and its conversation stay");
    assert!(!c.at("link").b("pane") && !c.at("link").b("workspace"), "no herdr id of a closed space is read for it: {:?}", c.at("link"));
    let r = row(&id);
    let line = sw::shown::row_says::sentence(&r).text();
    assert_eq!(line, format!("Which format? · asleep since {}", sw::after::far::clock(sw::sleep::since(&c))));
    assert_eq!((r.s("state"), r.s("kind")), ("blocked", "question"), "it still waits for you");
}

#[test]
fn it_sleeps_only_when_nothing_else_runs_in_its_space_and_never_with_none() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let (id, _) = waiting(&w, "other");
    let t = task(&id);
    let p = t.at("link").t("pane");
    // a dev server it left running beside it, then a command of yours in another of its panes
    pane(&w, &p, |x| x["tool"] = json!(true));
    rest_for(&w, 2 * HOUR);
    assert!(!task(&id).b("asleep"));
    pane(&w, &p, |x| x["tool"] = json!(false));
    let mine = sw::herdr::Herdr::new(None).pane_split(&p, t.s("worktree"), "right", &[]).unwrap().t("pane_id");
    pane(&w, &mine, |x| x["busy"] = json!(true));
    pass(&w);
    assert!(!task(&id).b("asleep"));
    pane(&w, &mine, |x| x["busy"] = json!(false));
    // `none`: never
    sleep_after("none");
    pass(&w);
    assert!(!task(&id).b("asleep"));
    sleep_after("60m");
    pass(&w);
    assert!(task(&id).b("asleep"), "{:?}", task(&id));
}

#[test]
fn a_turn_meanwhile_starts_its_hour_again() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    let (id, _) = waiting(&w, "question");
    let p = task(&id).at("link").t("pane");
    pass(&w);
    sw::clock::advance(HOUR / 2);
    // something happened in its terminal: herdr's state changed
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["seq"] = json!(seq); } } });
    pass(&w);
    sw::clock::advance(HOUR / 2 + 60000);
    pass(&w);
    assert!(!task(&id).b("asleep"));
    sw::clock::advance(HOUR / 2);
    pass(&w);
    assert!(task(&id).b("asleep"));
}
