//! The command line on every machine: `list`, `list --query` and `list --archived` hold each other machine's tasks,
//! named by their machine first; a machine that does not answer is a line with why; `--here` keeps to this machine; a
//! task named alone (`details WEB-108`) is found on the one other machine that has it, refused when several have it.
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
/// This machine's name, as `list` puts it before its own tasks once there are others.
pub fn me() -> String { sw::remote::short_label(&sw::remote::check::hostname()) }

#[test]
fn list_holds_the_tasks_of_every_machine_that_answers_and_names_the_one_that_does_not() {
    let (w, far) = two_machines();
    let id = w.add("Mine here");
    let (v, said) = run(&["list"]).unwrap();
    let lines: Vec<&str> = said.lines().collect();
    // This machine's tasks are named by it too, in the text and in --json.
    assert!(lines[0].starts_with(&format!("{}:{}", me(), short(&id))) && lines[0].contains("Mine here"), "{said}");
    assert_eq!((v[0].s("id"), v[0].s("machine")), (id.as_str(), me().as_str()));
    assert!(lines.iter().any(|l| l.starts_with("vm-a:WEB-108 idle") && l.contains("Far work  · on it")), "{said}");
    assert!(!said.contains("Old far work"), "the archive is left out: {said}");
    assert_eq!(*lines.last().unwrap(), "vm-b did not answer: cannot connect (it refused the connection)");
    let far_one = v.as_array().unwrap().iter().find(|t| t.s("machine") == "vm-a").unwrap();
    assert_eq!((far_one.s("id"), far_one.s("title")), ("vm-a:web/108", "Far work"));
    assert!(v.as_array().unwrap().contains(&json!({ "machine": "vm-b", "unreachable": "cannot connect (it refused the connection)" })), "{v}");
    // The words looked for find another machine's task by its name, its note or its number.
    for q in ["web-108", "vm-a:WEB-108", "on it", "#108"] {
        let (v, said) = run(&["list", "--query", q]).unwrap();
        assert!(said.starts_with("vm-a:WEB-108"), "{q}: {said}");
        assert_eq!(v.as_array().unwrap().iter().filter(|t| t.b("id")).count(), 1, "{q}: {v}");
    }
    let (_, said) = run(&["list", "--archived"]).unwrap();
    assert!(said.starts_with("vm-a:WEB-7") && said.contains("Old far work") && said.contains("(archived)") && !said.contains("Far work  ·"), "{said}");
    // --here asks no one.
    let asked = far.asked().len();
    let (v, said) = run(&["list", "--here"]).unwrap();
    assert_eq!((far.asked().len(), v.as_array().unwrap().len()), (asked, 1), "{said}");
    assert!(!said.contains("vm-"), "{said}");
}

#[test]
fn a_task_named_alone_is_found_on_the_other_machine_and_refused_when_several_have_it() {
    let (w, far) = two_machines();
    found(&far, "vm-a", "web/108", "WEB-108");
    far.answers("vm-a", "do", &json!({ "ok": true, "details": { "task": { "id": "web/108", "title": "Far work" } } }));
    let (d, _) = run(&["details", "WEB-108"]).unwrap();
    assert_eq!(d.at("task").s("title"), "Far work");
    let (who, what, req) = far.asked().last().cloned().unwrap();
    assert_eq!((who.as_str(), what.as_str(), req.s("action"), req.s("id")), ("vm-a", "do", "details", "web/108"));
    // Found nowhere: refused as here, with the machine that did not answer named.
    far.answers("vm-a", "after", &json!({ "ok": true, "tasks": [{ "ref": "WEB-999", "found": false, "msg": "No task WEB-999" }] }));
    assert_eq!(run(&["details", "WEB-999"]).unwrap_err(), "No task WEB-999 (vm-b did not answer: cannot connect (it refused the connection))");
    // On two machines: refused, each named in full.
    found(&far, "vm-a", "web/108", "WEB-108");
    found(&far, "vm-b", "web/108", "WEB-108");
    let n = far.asked().len();
    assert_eq!(run(&["tell", "WEB-108", "hello"]).unwrap_err(), "WEB-108 is on several machines: vm-a:web/108, vm-b:web/108. Name the one you mean.");
    assert!(far.asked()[n..].iter().all(|(_, what, _)| what == "after"), "nothing was sent: {:?}", far.asked());
    // A task of this machine is this machine's: no one is asked.
    let id = w.add("Mine here");
    let n = far.asked().len();
    let (d, _) = run(&["details", &short(&id)]).unwrap();
    assert_eq!((d.at("task").s("id"), far.asked().len()), (id.as_str(), n));
}

#[test]
fn a_name_alone_with_archive_done_is_refused_here_and_nothing_goes_to_another_machine() {
    let (_w, far) = two_machines();
    found(&far, "vm-a", "web/108", "WEB-108");
    far.answers("vm-a", "do", &json!({ "ok": true, "msg": "web/108: archived" }));
    let n = far.asked().len();
    assert!(run(&["archive", "WEB-108", "--done"]).unwrap_err().starts_with("archive --done takes no id"));
    assert!(far.asked()[n..].iter().all(|(_, what, _)| what != "do"), "{:?}", far.asked());
}

#[test]
fn a_name_found_elsewhere_goes_there_by_its_id_and_a_silent_machine_is_still_named() {
    let (_w, far) = two_machines();
    found(&far, "vm-a", "web/108", "WEB-108");
    far.answers("vm-a", "do", &json!({ "ok": true, "msg": "web/108: told" }));
    let (_, said) = run(&["tell", "web/108", "hello"]).unwrap();
    let (_, _, req) = far.asked().last().cloned().unwrap();
    assert_eq!((req.s("action"), req.s("id")), ("tell", "web/108"));
    assert!(req.at("settings").is_object() || req.at("settings").is_array(), "{req}");
    assert!(said.ends_with("\nvm-b did not answer: cannot connect (it refused the connection)"), "{said}");
    // The id list --json gives is found by --query too.
    let (_, said) = run(&["list", "--query", "vm-a:web/108"]).unwrap();
    assert!(said.starts_with("vm-a:WEB-108"), "{said}");
}
