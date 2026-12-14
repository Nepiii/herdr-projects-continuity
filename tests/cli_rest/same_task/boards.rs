//! The three boards of tests/cli_rest/same_task.rs: this machine and two VMs whose short names clash, sharing repos,
//! keys and repo/n ids; herdr's registries of them; what each VM answers (as a new version, or an older one that says
//! neither the id of the task acted on nor its names); and what a name finds on each.
use crate::common;
use crate::far::{theirs, Far};
use common::*;
use serde_json::{json, Value};
use sw::json::*;

pub(super) const A: &str = "vm-a.groupe-a.test";
pub(super) const B: &str = "vm-a.groupe-b.test";
/// The VMs' tasks: board, id, its key there, title, archived, description. On A, LOC is web's key; on B, proj's. Here,
/// LOC is proj's, APP web's: every repo is on all three, keyed here, so a key of this machine put on another one's task
/// names another task (vm-a:APP-1 is A's proj/1, not its web/1). Their words name tasks too, as their machine names them: shown as sent, they are no name of this one.
pub(super) const THEIRS: [(&str, &str, &str, &str, bool, &str); 6] = [
    (A, "proj/1", "APP-1", "A proj one", true, "Waits for LOC-1 there."),
    (A, "web/1", "LOC-1", "A web one: fix HTTP/500 after proj/1, then vm-b: web/1", false, "Run git switch release/2026 first."),
    (B, "proj/1", "LOC-1", "B proj one after LOC-1", false, ""),
    (B, "web/1", "WEB-1", "B web one", false, "vm-a:proj/1 first"),
    (A, "web/2", "LOC-2", "A web two", false, ""),
    (B, "web/2", "WEB-2", "B web two", false, ""),
];
/// On each VM, web/1 waits for its proj/1, which its words name by its key there: APP-1 on A (here, web/1's key),
/// LOC-1 on B (here, proj/1's). Board, task, the one it waits for.
pub(super) const WAITS: [(&str, &str, &str); 2] = [(A, "web/1", "proj/1"), (B, "web/1", "proj/1")];
/// What a VM's words say its task waits for: the other's key there.
fn waits_words(host: &str, id: &str) -> Option<String> {
    WAITS.iter().find(|w| w.0 == host && w.1 == id).and_then(|w| THEIRS.iter().find(|t| t.0 == host && t.1 == w.2)).map(|t| format!("queued after {}", t.2))
}
/// The tasks a task is about with what each waits for on its VM.
pub(super) fn with_waits(mut tasks: Vec<Task>) -> Vec<Task> {
    let more: Vec<Task> = tasks.iter().flat_map(|(b, id)| WAITS.iter().filter(move |w| w.0 == b && w.1 == id).map(|w| (w.0.to_string(), w.2.to_string()))).collect();
    tasks.extend(more);
    tasks
}
thread_local! { static OLDER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Whether the VMs answer as an older version: no id of the task acted on, no names (remote/words.rs).
pub(super) fn older(on: bool) { OLDER.with(|o| o.set(on)); }
/// A VM's names, as its answers send them: its repos and their keys (none from an older version).
fn names(host: &str, mut j: Value) -> Value {
    if OLDER.with(|o| o.get()) { if let Some(o) = j.as_object_mut() { o.remove("id"); } return j; }
    j["names"] = Value::Object(THEIRS.iter().filter(|t| t.0 == host).map(|t| (t.1.split('/').next().unwrap().to_string(), json!(t.2.split('-').next().unwrap()))).collect());
    j
}
/// A task: its board ("here" or a VM's host) and its id there.
pub(super) type Task = (String, String);
pub(super) const HERE: &str = "here";

/// The herdr registries of machines: the two VMs named apart, named alike (in both orders), one alone, B named vm-a,
/// none, B named as this machine's key LOC-1, and B named both LOC-1 and vm-a.
pub(super) const REGISTRIES: [&str; 8] = ["apart", "alike", "alike-reversed", "a-alone", "b-as-vm-a", "none", "b-as-a-key", "b-twice"];
pub(super) fn registry(name: &str) -> Value {
    let m = |id: &str, label: &str, host: &str| json!({ "id": id, "label": label, "ssh_target": format!("me@{host}"), "session": "default", "enabled": true });
    let (a, b, b_as_a) = (m("a", "vm-a", A), m("b", "vm-b", B), m("b", "vm-a.groupe-b", B));
    match name {
        "apart" => json!([a, b]), "alike" => json!([m("a", "vm-a.groupe-a", A), b_as_a]), "alike-reversed" => json!([b_as_a, m("a", "vm-a.groupe-a", A)]),
        "a-alone" => json!([a]), "b-as-vm-a" => json!([b_as_a]), "b-as-a-key" => json!([a, m("b", "LOC-1", B)]),
        "b-twice" => json!([m("b", "LOC-1", B), m("b2", "vm-a", B)]), _ => json!([]),
    }
}
pub(super) fn use_registry(w: &World, name: &str) { std::fs::create_dir_all(&w.fake.dir).unwrap(); std::fs::write(w.fake.dir.join("machines.json"), registry(name).to_string()).unwrap(); }
/// The board each name stands for in a registry: a VM's host. A name two machines share stands for both.
pub(super) fn boards_named(reg: &str, name: &str) -> Vec<String> {
    registry(reg).as_array().unwrap().iter().filter(|m| sw::remote::short_label(m.s("label")) == name).map(|m| m.s("ssh_target").trim_start_matches("me@").to_string()).collect()
}

/// What a name finds on a board, as that board's own `find` would: its id, its key there, here the real board's.
pub(super) fn find(board: &str, name: &str) -> Option<String> {
    if board == HERE { return sw::store::tasks::find(name).ok().map(|t| t.t("id")); }
    THEIRS.iter().find(|t| t.0 == board && (t.1 == name || t.2.eq_ignore_ascii_case(name))).map(|t| t.1.to_string())
}
pub(super) fn by_title(title: &str) -> Option<Task> {
    if let Some(t) = THEIRS.iter().find(|t| t.3 == title) { return Some((t.0.into(), t.1.into())); }
    sw::store::tasks::list(sw::store::tasks::ListOpts { include_archived: true, ..Default::default() }).into_iter().find(|t| t.s("title") == title).map(|t| (HERE.into(), t.t("id")))
}

/// Each VM answers as its board would: its list, for one name or id what each action says, and what it finds of
/// `looked` (asked for by its name there: a task to wait for, or a name read on every machine).
pub(super) fn teach(far: &Far, name: &str, looked: &str) {
    for host in [A, B] {
        let rid = sw::after::far::split(name).map(|x| x.1).unwrap_or_else(|| name.to_string());
        let found = THEIRS.iter().find(|t| t.0 == host && Some(t.1) == find(host, looked).as_deref());
        far.answers(host, "after", &json!({ "ok": true, "tasks": [match found { Some(t) => json!({ "ref": looked, "found": true, "own": t.1, "id": t.1, "name": t.2, "stand": "open" }), None => json!({ "ref": looked, "found": false, "msg": format!("No task {looked}") }) }] }));
        let t = THEIRS.iter().find(|t| t.0 == host && Some(t.1) == find(host, &rid).as_deref());
        let no = json!({ "ok": false, "msg": format!("No task {rid}") });
        // As its door answers (remote.rs: door, remote/act.rs: with_id): with the id of the task acted on.
        let says = |ok: &str| names(host, t.map(|t| if t.4 { json!({ "ok": false, "msg": format!("{} is archived. Restore it before making changes.", t.1), "id": t.1 }) } else { json!({ "ok": true, "msg": format!("{}: {ok}", t.1), "id": t.1 }) }).unwrap_or(no.clone()));
        let waits = t.and_then(|t| waits_words(host, t.1));
        far.answers(host, "do.tell", &says("told"));
        far.answers(host, "do.archive", &says("archived. ? has undo, and the archive."));
        far.answers(host, "do.delegate", &says(&waits.as_ref().map(|w| format!("delegated, it is {w} and starts by itself once that is done")).unwrap_or("delegated".into())));
        let after = |t: &(&str, &str, &str, &str, bool, &str)| WAITS.iter().find(|w| w.0 == host && w.1 == t.1).map(|w| json!({ "waitsFor": [w.2] })).unwrap_or(Value::Null);
        far.answers(host, "do.details", &names(host, t.map(|t| json!({ "ok": true, "details": { "task": { "id": t.1, "title": t.3, "description": t.5, "note": waits.clone().unwrap_or_default() }, "after": after(t) } })).unwrap_or(no.clone())));
    }
}
pub(super) fn lists(far: &Far) {
    for host in [A, B] {
        let tasks: Vec<Value> = THEIRS.iter().filter(|t| t.0 == host).map(|t| {
            let mut v = theirs(1);
            v["id"] = json!(t.1); v["key"] = json!(t.2.split('-').next().unwrap()); v["title"] = json!(t.3); v["description"] = json!(t.5);
            if t.4 { v["archivedAt"] = json!(1); }
            if let Some(w) = waits_words(host, t.1) { v["note"] = json!(w); }
            v
        }).collect();
        far.answers(host, "list", &names(host, json!({ "host": host, "version": "1.2.41", "tasks": tasks })));
    }
}

pub(super) const MINE: [&str; 4] = ["Mac proj one", "Mac proj two", "Mac proj three", "Mac proj four"];
pub(super) const MAC_WEB: &str = "Mac web one";

/// This machine (proj keyed LOC: proj/1, proj/2 archived, proj/3, and proj/4 to wait for a VM's task; web keyed APP:
/// web/1) and the two VMs,
/// the machines of herdr's registry.
pub(super) fn three_boards() -> (World, Far) {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "auto" }), ..Default::default() });
    let far = Far::new(&w.base);
    for (n, title) in MINE.iter().enumerate() { assert_eq!(w.add(title), format!("proj/{}", n + 1)); }
    let web = w.base.join("web");
    std::fs::create_dir_all(&web).unwrap();
    for git in [&["init", "-q", "-b", "main"][..], &["commit", "-q", "--allow-empty", "-m", "init"]] { assert!(std::process::Command::new("git").args(git).current_dir(&web).status().unwrap().success()); }
    assert_eq!(sw::actions::filing::add(&web, MAC_WEB, Default::default()).unwrap().t("id"), "web/1");
    for (repo, key) in [("proj", "LOC"), ("web", "APP")] {
        sw::actions::settings::settings_command("set", &["set".into(), "repo.key".into()], &sw::actions::settings::Where { task: None, repo: Some(repo.into()), automation: None, coord: None }, Some(json!(key))).unwrap();
    }
    sw::store::tasks::set("proj/2", json!({ "archivedAt": 1 })).unwrap();
    (w, far)
}
