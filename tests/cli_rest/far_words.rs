//! What the program prints puts this machine's keys in its words (`proj/1` -> `LOC-1`), but never in another
//! machine's: not in an id said with its machine (`vm-a:proj/1`), and not in a message that machine sent. There a key
//! of this machine would name another task (cli/mod.rs: shown).
use super::every_machine::{found, run};
use crate::common;
use crate::far::Far;
use common::*;
use serde_json::json;

/// Two machines, and this machine's repo proj keyed LOC: on vm-a, LOC may name another repo.
fn world_loc() -> (World, Far) {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a, vm-b" }), ..Default::default() });
    let far = Far::new(&w.base);
    w.add("Mine here");
    sw::actions::settings::settings_command("set", &["set".into(), "repo.key".into()], &sw::actions::settings::Where { task: None, repo: Some("proj".into()), automation: None, coord: None }, Some(json!("LOC"))).unwrap();
    (w, far)
}

#[test]
fn an_id_said_with_its_machine_is_never_given_a_key_of_this_machine() {
    let (_w, far) = world_loc();
    found(&far, "vm-a", "proj/1", "WEB-1");
    found(&far, "vm-b", "proj/1", "WEB-1");
    let a = ["details", "WEB-1"];
    let e = run(&a).unwrap_err();
    assert_eq!(sw::cli::shown(&e), "That name is on several machines: vm-a:proj/1, vm-b:proj/1. Name the one you mean.");
    // This machine's own ids still read by their key, beside another machine's, whatever their repo's name.
    let keys: sw::store::keys::Keys = [("proj".to_string(), "LOC".to_string()), ("c++".to_string(), "CPP".to_string())].into();
    assert_eq!(sw::cli::put_keys("proj/1 waits for vm-a:proj/2, vm-a:c++/3 and c++/4", &keys), "LOC-1 waits for vm-a:proj/2, vm-a:c++/3 and CPP-4");
}

#[test]
fn a_message_another_machine_sent_is_shown_as_it_sent_it() {
    let (_w, far) = world_loc();
    // Its words as it sent them, each task they name by its own names (`names`) written with its machine.
    let names = json!({ "proj": "WEB" });
    far.answers("vm-a", "do", &json!({ "ok": false, "msg": "proj/1 is archived. Restore it before making changes.", "id": "proj/1", "names": names }));
    let a = ["tell", "vm-a:proj/1", "hello"];
    let e = run(&a).unwrap_err();
    assert_eq!(sw::cli::shown(&e), "vm-a:proj/1 is archived. Restore it before making changes.");
    far.answers("vm-a", "do", &json!({ "ok": true, "msg": "WEB-1: told, see proj/2", "id": "proj/1", "names": names }));
    let (_, said) = run(&a).unwrap();
    assert_eq!(sw::cli::shown(&said), "vm-a:proj/1: told, see vm-a:proj/2");
    // An older version, which sends no names: its words untouched, marked as its own, after the task as typed.
    far.answers("vm-a", "do", &json!({ "ok": false, "msg": "proj/1 is archived. Restore it before making changes." }));
    assert_eq!(sw::cli::shown(&run(&a).unwrap_err()), "vm-a:proj/1: refused there. «proj/1 is archived. Restore it before making changes.» (that machine's own words: it runs an older version, so the tasks they name are not this machine's)");
    far.answers("vm-a", "do", &json!({ "ok": true, "msg": "Sent to the agent" }));
    assert_eq!(sw::cli::shown(&run(&a).unwrap().1), "vm-a: Sent to the agent");
}
