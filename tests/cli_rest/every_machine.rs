//! The command line on every machine: `list`, `list --query` and `list --archived` name every task by its machine,
//! this one's too, alone or not, and name a machine that did not answer with why; `--here` keeps to this machine. A
//! reading (`details`, `show`) finds a task named alone on the one other machine that has it.
use crate::common;
use crate::far::{theirs, Far};
use common::*;
use serde_json::{json, Value};
use sw::cli::{flags::parse, tasks::command};
use sw::json::*;

pub fn run(a: &[&str]) -> Result<(Value, String), String> { command(a[0], &parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())).map_err(|e| e.msg) }
pub const REFUSED: &str = "ssh: connect to host vm-b port 22: Connection refused\n";
/// vm-a has WEB-108 (and an archived WEB-7); vm-b does not answer.
pub fn two_machines() -> (World, Far) {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a, vm-b" }), ..Default::default() });
    let far = Far::new(&w.base);
    let mut t = theirs(108);
    t["id"] = json!("web/108"); t["n"] = json!(108); t["key"] = json!("WEB"); t["title"] = json!("Far work"); t["note"] = json!("on it");
    let mut old = theirs(7);
    old["id"] = json!("web/7"); old["n"] = json!(7); old["key"] = json!("WEB"); old["title"] = json!("Old far work"); old["archivedAt"] = json!(1);
    far.tasks("vm-a", "1.2.41", json!([t, old]));
    for what in ["list", "after"] { far.ends("vm-b", what, "", REFUSED, 255); }
    (w, far)
}
pub fn found(far: &Far, label: &str, id: &str, name: &str) { far.answers(label, "after", &json!({ "ok": true, "tasks": [{ "ref": name, "found": true, "own": id, "id": id, "name": name }] })); }
/// This machine's name, as `herdr-projects machines` says it and `list` puts it before its own tasks.
pub fn me() -> String { sw::remote::check::hostname() }
pub const SILENT: &str = "vm-b did not answer: cannot connect (it refused the connection)";

#[test]
fn list_names_every_task_by_its_machine_and_the_machine_that_did_not_answer() {
    let (w, far) = two_machines();
    let id = w.add("Mine here");
    let (v, said) = run(&["list"]).unwrap();
    let lines: Vec<&str> = said.lines().collect();
    assert!(lines[0].starts_with(&format!("{}:{}", me(), short(&id))) && lines[0].contains("Mine here"), "{said}");
    assert_eq!((v[0].s("id"), v[0].s("machine")), (id.as_str(), me().as_str()));
    assert!(lines.iter().any(|l| l.starts_with("vm-a:WEB-108 idle") && l.contains("Far work  · on it")), "{said}");
    assert!(!said.contains("Old far work"), "the archive is left out: {said}");
    assert_eq!(*lines.last().unwrap(), SILENT);
    let far_one = v.as_array().unwrap().iter().find(|t| t.s("machine") == "vm-a").unwrap();
    assert_eq!((far_one.s("id"), far_one.s("title")), ("vm-a:web/108", "Far work"));
    assert!(v.as_array().unwrap().contains(&json!({ "machine": "vm-b", "unreachable": "cannot connect (it refused the connection)" })), "{v}");
    // The words looked for find another machine's task by its name, its id, its note or its number.
    for q in ["web-108", "vm-a:WEB-108", "vm-a:web/108", "on it", "#108"] {
        let (v, said) = run(&["list", "--query", q]).unwrap();
        assert!(said.starts_with("vm-a:WEB-108"), "{q}: {said}");
        assert_eq!(v.as_array().unwrap().iter().filter(|t| t.b("id")).count(), 1, "{q}: {v}");
    }
    let (_, said) = run(&["list", "--archived"]).unwrap();
    assert!(said.starts_with("vm-a:WEB-7") && said.contains("Old far work") && said.contains("(archived)") && !said.contains("Far work  ·"), "{said}");
    // --here asks no one, and still names this machine.
    let asked = far.asked().len();
    let (v, said) = run(&["list", "--here"]).unwrap();
    assert_eq!((far.asked().len(), v.as_array().unwrap().len()), (asked, 1), "{said}");
    assert!(said.starts_with(&format!("{}:", me())) && !said.contains("vm-"), "{said}");
}

#[test]
fn list_names_this_machine_when_it_is_the_only_one() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "none" }), ..Default::default() });
    let id = w.add("Alone");
    let (v, said) = run(&["list"]).unwrap();
    assert!(said.starts_with(&format!("{}:{} ", me(), short(&id))), "{said}");
    assert_eq!((v[0].s("id"), v[0].s("machine")), (id.as_str(), me().as_str()));
    // The name list gives is taken back.
    let (d, _) = run(&["details", &format!("{}:{}", me(), short(&id))]).unwrap();
    assert_eq!(d.at("task").s("id"), id);
}

#[test]
fn a_reading_finds_a_task_named_alone_on_the_other_machine_and_names_the_silent_one() {
    let (w, far) = two_machines();
    found(&far, "vm-a", "web/108", "WEB-108");
    far.answers("vm-a", "do", &json!({ "ok": true, "details": { "task": { "id": "web/108", "title": "Far work" } } }));
    let (d, said) = run(&["details", "WEB-108"]).unwrap();
    assert_eq!((d.at("task").s("title"), d.at("unreachable")), ("Far work", &json!([SILENT])));
    assert!(said.ends_with(&format!("\n{SILENT}")), "{said}");
    let (who, what, req) = far.asked().last().cloned().unwrap();
    assert_eq!((who.as_str(), what.as_str(), req.s("action"), req.s("id")), ("vm-a", "do", "details", "web/108"));
    far.answers("vm-a", "do", &json!({ "ok": true, "msg": "worker.agent claude", "show": { "settings": [{ "name": "worker.agent" }], "problems": [] } }));
    for args in [vec!["show", "WEB-108"], vec!["show", "--task", "web/108"]] {
        let (v, said) = run(&args).unwrap();
        assert_eq!(v.at("settings").get(0).map(|s| s.s("name").to_string()), Some("worker.agent".into()), "{args:?}");
        assert!(said.starts_with("worker.agent claude") && said.ends_with(SILENT), "{args:?}: {said}");
    }
    // An attempt there is that attempt, not its task.
    far.answers("vm-a", "after", &json!({ "ok": true, "tasks": [{ "ref": "web/1a", "found": true, "own": "web/1a", "id": "web/1", "name": "WEB-1" }] }));
    run(&["details", "web/1a"]).unwrap();
    assert_eq!(far.asked().last().unwrap().2.s("id"), "web/1a");
    // Found nowhere: refused as here, the silent machine named.
    far.answers("vm-a", "after", &json!({ "ok": true, "tasks": [{ "ref": "WEB-999", "found": false, "msg": "No task WEB-999" }] }));
    assert_eq!(run(&["details", "WEB-999"]).unwrap_err(), format!("No task WEB-999\n{SILENT}"));
    // A task of this machine is this machine's: no one is asked.
    let id = w.add("Mine here");
    let n = far.asked().len();
    let (d, _) = run(&["details", &short(&id)]).unwrap();
    assert_eq!((d.at("task").s("id"), far.asked().len()), (id.as_str(), n));
}
