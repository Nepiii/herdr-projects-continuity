//! An action on another machine's task takes its full id (`vm-a:web/108`): a name alone that is not here is refused
//! with the full id to type, a flag the request would drop is refused, and every refusal after machines were asked
//! names each one that did not answer.
use super::every_machine::{found, run, two_machines, SILENT};
use crate::common;
use crate::far::Far;
use common::*;
use serde_json::json;
use sw::json::*;

#[test]
fn an_action_takes_another_machines_task_by_its_full_id_only() {
    let (_w, far) = two_machines();
    found(&far, "vm-a", "web/108", "WEB-108");
    far.answers("vm-a", "do", &json!({ "ok": true, "msg": "web/108: done" }));
    for args in [vec!["archive", "WEB-108"], vec!["tell", "web/108", "hello"], vec!["delegate", "WEB-108"], vec!["approve", "WEB-108"], vec!["stop", "WEB-108"], vec!["describe", "WEB-108", "x"]] {
        let n = far.asked().len();
        assert_eq!(run(&args).unwrap_err(), format!("{} is no task of this machine: it is vm-a:web/108. Name it so: its machine first. Nothing was done.\n{SILENT}", args[1]), "{args:?}");
        assert!(far.asked()[n..].iter().all(|x| x.1 != "do"), "{args:?}: nothing was sent");
    }
    // By its full id, it goes there, its repo's settings with it.
    let (_, said) = run(&["tell", "vm-a:web/108", "hello"]).unwrap();
    let (who, _, req) = far.asked().last().cloned().unwrap();
    assert_eq!((who.as_str(), req.s("action"), req.s("id"), said.as_str()), ("vm-a", "tell", "web/108", "vm-a: web/108: done"));
    assert!(req.at("settings").is_object() || req.at("settings").is_array(), "{req}");
    // A flag the request would not carry is refused, nothing sent.
    let n = far.asked().len();
    assert_eq!(run(&["delegate", "vm-a:WEB-108", "--after", "WEB-1"]).unwrap_err(), "--after does not go with another machine's task (vm-a:WEB-108): delegate it there, on vm-a. Nothing was done.");
    assert_eq!(far.asked().len(), n);
    // A command that cannot reach another machine says where it is.
    assert_eq!(run(&["describe", "vm-a:web/108", "x"]).unwrap_err(), "vm-a:web/108 is a task of vm-a: describe works on this machine's tasks only. Nothing was done.");
    // archive --done takes no id, whatever machine has it.
    assert!(run(&["archive", "WEB-108", "--done"]).unwrap_err().starts_with("archive --done takes no id"));
}

#[test]
fn a_refusal_after_several_machines_were_asked_names_each_that_did_not_answer() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a, vm-b, vm-c" }), ..Default::default() });
    let far = Far::new(&w.base);
    for host in ["vm-b", "vm-c"] { for what in ["list", "after"] { far.ends(host, what, "", "ssh: connect to host x port 22: Connection refused\n", 255); } }
    found(&far, "vm-a", "web/1", "WEB-1");
    let silent = |m: &str| format!("{m} did not answer: cannot connect (it refused the connection)");
    far.answers("vm-a", "after", &json!({ "ok": true, "tasks": [{ "ref": "WEB-2", "found": false }] }));
    assert_eq!(run(&["details", "WEB-2"]).unwrap_err(), format!("No task WEB-2\n{}\n{}", silent("vm-b"), silent("vm-c")));
    found(&far, "vm-a", "web/1", "WEB-1");
    found(&far, "vm-b", "web/1", "WEB-1");
    assert_eq!(run(&["details", "WEB-1"]).unwrap_err(), format!("WEB-1 is on several machines: vm-a:web/1, vm-b:web/1. Name the one you mean. Nothing was done.\n{}", silent("vm-c")));
}
