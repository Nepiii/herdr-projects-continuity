//! A reading of another machine's task shows it as that machine sent it: its id with its machine first, from its own
//! field, and its words (title, description, note) untouched, never with a key of this machine put in. The machines
//! asked that did not answer are named, and a name on several machines is refused with each id.
use super::every_machine::{found, me, run, two_machines};
use crate::common;
use crate::far::{theirs, Far};
use common::*;
use serde_json::json;
use sw::json::*;

/// What the program prints, as cli/mod.rs prints it.
fn printed(cmd: &str, out: &(serde_json::Value, String)) -> String {
    if sw::remote::resolve::as_is(cmd, false, &out.0) { out.1.clone() } else { sw::store::keys::say_ids(&out.1, &sw::store::keys::repo_keys()) }
}

#[test]
fn a_reading_of_another_machines_task_keeps_its_words_and_says_its_id_with_its_machine() {
    let (w, far) = two_machines();
    w.add("Mine here");
    // This machine's repo proj has the key LOC; vm-a's proj/7 is another task.
    sw::actions::settings::settings_command("set", &["set".into(), "repo.key".into()], &sw::actions::settings::Where { task: None, repo: Some("proj".into()), automation: None, coord: None }, Some(json!("LOC"))).unwrap();
    let (title, desc) = ("Fix HTTP/500 after proj/2", "Run git switch release/2026 first.");
    let mut t = theirs(7);
    t["id"] = json!("proj/7"); t["n"] = json!(7); t["key"] = json!("WEB"); t["title"] = json!(title); t["description"] = json!(desc);
    far.tasks("vm-a", "1.2.41", json!([t]));
    let out = run(&["list", "--query", "HTTP/500"]).unwrap();
    let text = printed("list", &out);
    assert!(text.starts_with(&format!("vm-a:proj/7 idle      {title}")), "{text}");
    assert_eq!((out.0[0].s("id"), out.0[0].s("title"), out.0[0].s("machine")), ("vm-a:proj/7", title, "vm-a"));
    assert!(printed("list", &run(&["list"]).unwrap()).lines().any(|l| l.starts_with(&format!("{}:LOC-1", me()))), "this machine's keys stay");
    found(&far, "vm-a", "proj/7", "WEB-7");
    far.answers("vm-a", "do", &json!({ "ok": true, "details": { "task": { "id": "proj/7", "title": title, "description": desc } } }));
    for r in ["proj/7", "vm-a:WEB-7"] {
        let out = run(&["details", r]).unwrap();
        assert_eq!((out.0.at("task").s("id"), out.0.at("task").s("title"), out.0.at("task").s("description"), out.0.s("machine")), ("vm-a:proj/7", title, desc, "vm-a"), "{r}");
        let text = printed("details", &out);
        assert!(text.contains("\"vm-a:proj/7\"") && text.contains(title) && text.contains(desc) && !text.contains("LOC-"), "{r}: {text}");
    }
}

#[test]
fn a_name_on_several_machines_is_refused_with_each_id_and_every_silent_machine_named() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a, vm-b, vm-c" }), ..Default::default() });
    let far = Far::new(&w.base);
    for what in ["list", "after"] { far.ends("vm-c", what, "", "ssh: connect to host vm-c port 22: Connection refused\n", 255); }
    found(&far, "vm-a", "web/1", "WEB-1");
    found(&far, "vm-b", "web/1", "WEB-1");
    let silent = "vm-c did not answer: cannot connect (it refused the connection)";
    assert_eq!(run(&["details", "WEB-1"]).unwrap_err(), format!("That name is on several machines: vm-a:web/1, vm-b:web/1. Name the one you mean.\n{silent}"));
    assert!(far.asked().iter().all(|x| x.1 != "do"), "nothing was read");
}
