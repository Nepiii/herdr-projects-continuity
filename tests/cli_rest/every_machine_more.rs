//! The one look-up of a named task, case by case of its review: an attempt of another machine is that attempt, two
//! machines that share a first DNS part are each named whole, `show` and the other commands reach the task where it
//! is or refuse by name, and a machine that did not answer stays in the answer whatever was found.
use super::every_machine::{found, me, run, two_machines, REFUSED};
use crate::common;
use crate::far::{theirs, Far};
use common::*;
use serde_json::json;
use sw::json::*;

#[test]
fn an_attempt_of_another_machine_named_alone_is_that_attempt_not_its_task() {
    let (_w, far) = two_machines();
    far.answers("vm-a", "after", &json!({ "ok": true, "tasks": [{ "ref": "web/1a", "found": true, "own": "web/1a", "id": "web/1", "name": "WEB-1" }] }));
    far.answers("vm-a", "do", &json!({ "ok": true, "msg": "web/1a: archived" }));
    run(&["archive", "web/1a"]).unwrap();
    let (who, _, req) = far.asked().last().cloned().unwrap();
    assert_eq!((who.as_str(), req.s("action"), req.s("id")), ("vm-a", "archive", "web/1a"));
}

#[test]
fn two_machines_with_the_same_first_dns_part_are_each_named_whole_and_reached_as_named() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a.groupe-a.test, vm-a.groupe-b.test" }), ..Default::default() });
    let far = Far::new(&w.base);
    let (a, b) = ("vm-a.groupe-a.test", "vm-a.groupe-b.test");
    for (host, key) in [(a, "OPS"), (b, "APP")] { let mut t = theirs(1); t["id"] = json!("web/1"); t["key"] = json!(key); far.tasks(host, "1.2.41", json!([t])); }
    let (v, said) = run(&["list"]).unwrap();
    let ids: Vec<&str> = v.as_array().unwrap().iter().map(|t| t.s("id")).collect();
    assert_eq!(ids, vec![format!("{a}:web/1"), format!("{b}:web/1")], "{said}");
    assert!(said.contains(&format!("{b}:APP-1")), "{said}");
    // APP-1 is on groupe-b only: the command goes there, never to groupe-a.
    far.answers(a, "after", &json!({ "ok": true, "tasks": [{ "ref": "APP-1", "found": false, "msg": "No task APP-1" }] }));
    found(&far, b, "web/1", "APP-1");
    far.answers(b, "do", &json!({ "ok": true, "msg": "web/1: archived" }));
    run(&["archive", "APP-1"]).unwrap();
    let dos: Vec<String> = far.asked().into_iter().filter(|x| x.1 == "do").map(|x| x.0).collect();
    assert_eq!(dos, vec![b.to_string()]);
    // The shared first part alone names no machine.
    assert_eq!(run(&["details", "vm-a:web/1"]).unwrap_err(), format!("vm-a names 2 machines: {a}, {b}. Name the one you mean."));
}

#[test]
fn show_reaches_another_machines_task_and_a_command_that_cannot_says_where_it_is() {
    let (_w, far) = two_machines();
    found(&far, "vm-a", "web/108", "WEB-108");
    far.answers("vm-a", "do", &json!({ "ok": true, "msg": "worker.agent claude", "show": { "settings": [{ "name": "worker.agent" }], "problems": [] } }));
    for args in [vec!["show", "WEB-108"], vec!["show", "--task", "web/108"]] {
        let (v, said) = run(&args).unwrap();
        assert_eq!((v.at("settings").get(0).map(|s| s.s("name").to_string()), said.lines().next()), (Some("worker.agent".into()), Some("worker.agent claude")), "{args:?}");
        assert_eq!(far.asked().last().unwrap().2.s("action"), "show");
    }
    assert_eq!(run(&["describe", "WEB-108", "words"]).unwrap_err(), "vm-a:web/108 is a task of vm-a: describe works on this machine's tasks only. Nothing was done.");
}

#[test]
fn a_machine_that_did_not_answer_stays_in_the_answer_whatever_was_found() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a, vm-b, vm-c" }), ..Default::default() });
    let far = Far::new(&w.base);
    for what in ["list", "after"] { far.ends("vm-c", what, "", REFUSED, 255); }
    found(&far, "vm-a", "web/1", "WEB-1");
    far.answers("vm-b", "after", &json!({ "ok": true, "tasks": [{ "ref": "WEB-1", "found": false, "msg": "No task WEB-1" }] }));
    far.answers("vm-a", "do", &json!({ "ok": true, "details": { "task": { "id": "web/1" } } }));
    let silent = "vm-c did not answer: cannot connect (it refused the connection)";
    let (d, said) = run(&["details", "WEB-1"]).unwrap();
    assert_eq!(d.at("unreachable"), &json!([silent]));
    assert!(said.ends_with(&format!("\n{silent}")), "{said}");
    found(&far, "vm-b", "web/1", "WEB-1");
    assert_eq!(run(&["approve", "WEB-1"]).unwrap_err(), format!("WEB-1 is on several machines: vm-a:web/1, vm-b:web/1. Name the one you mean. ({silent})"));
    // This machine's own name before a task of it is that task, here.
    let id = w.add("Mine here");
    let (d, _) = run(&["details", &format!("{}:{}", me(), id)]).unwrap();
    assert_eq!(d.at("task").s("id"), id);
}
