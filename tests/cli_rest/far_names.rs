//! Every output of another machine's task names it `<machine>:<repo>/<n>`, its real id there, and never by a key: not
//! this machine's, which may name another task of the same repo name, nor that machine's. Each output is read as a
//! person reads it (with this machine's keys put in, as the program prints it) and as --json gives it.
use super::every_machine::{found, run, two_machines};
use crate::far::theirs;
use serde_json::{json, Value};
use sw::store::keys::{repo_keys, say_ids};

/// What the program prints of an answer, as cli/mod.rs prints it: --json the value, else the words with keys put in.
fn shown(out: Result<(Value, String), String>) -> [String; 2] {
    match out {
        Ok((v, said)) => [say_ids(&said, &repo_keys()), v.to_string()],
        Err(e) => [say_ids(&e, &repo_keys()), String::new()],
    }
}
/// No key, and every id of vm-a's repo `proj` said with vm-a first.
fn holds_no_key(what: &str, out: &str) {
    assert!(!out.contains("LOC-") && !out.contains("WEB-"), "{what}: a key: {out}");
    let ids = regex::Regex::new(r"(.{0,5})proj/\d+").unwrap();
    for c in ids.captures_iter(out) { assert!(c[1].ends_with("vm-a:"), "{what}: an id without its machine: {out}"); }
}

#[test]
fn no_output_of_another_machines_task_names_it_by_a_key() {
    let (w, far) = two_machines();
    w.add("Mine here");
    sw::actions::settings::settings_command("set", &["set".into(), "repo.key".into()], &sw::actions::settings::Where { task: None, repo: Some("proj".into()), automation: None, coord: None }, Some(json!("LOC"))).unwrap();
    let mut t = theirs(7);
    t["id"] = json!("proj/7"); t["n"] = json!(7); t["key"] = json!("WEB"); t["title"] = json!("Far seven"); t["note"] = json!("waits for proj/2");
    far.tasks("vm-a", "1.2.41", json!([t]));
    found(&far, "vm-a", "proj/7", "WEB-7");
    let mut outs: Vec<(String, [String; 2])> = vec![];
    let (v, said) = run(&["list"]).unwrap();
    let far_lines: Vec<&str> = say_ids(&said, &repo_keys()).leak().lines().filter(|l| l.starts_with("vm-a")).collect();
    outs.push(("list".into(), [far_lines.join("\n"), v.as_array().unwrap().iter().filter(|t| t["machine"] == "vm-a").map(|t| t.to_string()).collect()]));
    far.answers("vm-a", "do", &json!({ "ok": true, "details": { "task": { "id": "proj/7", "title": "Far seven", "after": ["proj/2"] }, "said": "proj/7 waits for proj/2" } }));
    outs.push(("details".into(), shown(run(&["details", "proj/7"]))));
    outs.push(("details by name".into(), shown(run(&["details", "vm-a:proj/7"]))));
    far.answers("vm-a", "do", &json!({ "ok": false, "msg": "proj/7 is archived. Restore it before making changes." }));
    outs.push(("tell refused there".into(), shown(run(&["tell", "vm-a:proj/7", "hello"]))));
    far.answers("vm-a", "do", &json!({ "ok": true, "msg": "proj/7: restored" }));
    outs.push(("restore".into(), shown(run(&["restore", "vm-a:proj/7"]))));
    far.answers("vm-a", "do", &json!({ "ok": true, "msg": "proj/7: approved" }));
    outs.push(("approve".into(), shown(run(&["approve", "vm-a:proj/7"]))));
    outs.push(("an action named alone".into(), shown(run(&["archive", "proj/7"]))));
    outs.push(("a command that cannot reach it".into(), shown(run(&["describe", "vm-a:proj/7", "x"]))));
    for (what, [text, json]) in &outs { holds_no_key(what, text); holds_no_key(&format!("{what} --json"), json); }
    // It is said at all: each output names the task.
    for (what, [text, _]) in &outs { assert!(text.contains("vm-a:proj/7"), "{what}: {text}"); }
}
