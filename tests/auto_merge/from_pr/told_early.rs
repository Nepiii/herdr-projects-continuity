//! Words for a pull request taken over, told before its start: an agent starts on it with them.
use super::*;

#[test]
fn words_told_before_its_start_put_an_agent_on_it() {
    let w = board(json!({}));
    opened(&w);
    let id = taken(&w, &[]);
    assert!(["queued", "starting"].contains(&task(&id).s("stage")), "{}", task(&id).s("stage"));
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let said = sw::actions::talk::tell(&id, "WORD-ONE", false).unwrap().msg;
    assert!(said.contains("kept"), "{said}");
    until(&id, "working");
    assert_eq!(started(&w), ["agent"]);
    let p = prompts(&w, task(&id).at("link").s("pane")).join("\n");
    assert!(p.matches("WORD-ONE").count() == 1 && p.contains("The work is already on your branch"), "{p}");
}
