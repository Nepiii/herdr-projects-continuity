//! Who may say yes to a risky task: the human only, from their own terminal or a key of the board. A session's
//! `approve` is refused, also after a review that passed and a conform QA; one with no class reads as risky.
use super::*;

/// A task whose change touches a declared path (or, `risky` false, none), reviewed and held by a conform QA.
fn reviewed(risky: bool) -> (World, String) {
    let w = kept(json!({ "merge.by": "you", "review.when": "repos" }));
    declare(&w, Some("acme-gateway/\n"));
    let pass = json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": [] } });
    w.script(json!({ "worker": [change(if risky { "acme-gateway/app.mjs" } else { "f.txt" })], "reviewer": [pass], "qa": [{ "qa": {} }] }));
    let id = add(&w, "", &[]);
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("risk").s("class")), ("approval", if risky { "risqué" } else { "ordinaire" }), "{}", json!(t));
    assert_eq!((t.at("review").at("pass"), t.at("qa").at("conform")), (&json!(true), &json!(true)), "{}", json!(t));
    (w, id)
}
/// What follows runs where no terminal is attached: an agent's shell tool.
fn as_session<T>(f: impl FnOnce() -> T) -> T { sw::who_speaks::set_terminal(Some(false)); let out = f(); sw::who_speaks::set_terminal(Some(true)); out }
fn refused(w: &World, id: &str) {
    let e = as_session(|| approve(id, None, false)).err().expect("a session's approve of a risky task is refused").msg;
    assert!(e.contains("risky") && e.contains("Jean's approval") && e.contains("terminal or the board"), "{e}");
    assert_eq!(settle(id).s("stage"), "approval");
    assert!(!gh_log(w).contains("pr merge"), "{}", gh_log(w));
}

#[test]
fn a_sessions_approve_of_a_risky_task_is_refused_and_yours_from_a_terminal_merges_it() {
    let (w, id) = reviewed(true);
    refused(&w, &id);
    approve(&id, None, false).unwrap();
    assert_eq!(settle(&id).s("stage"), "done");
}
#[test]
fn a_key_of_the_board_says_yes_to_a_risky_task() {
    let (w, id) = reviewed(true);
    refused(&w, &id);
    as_session(|| { let _key = sw::who_speaks::by_key(); approve(&id, None, false) }).unwrap();
    assert_eq!(settle(&id).s("stage"), "done");
}
#[test]
fn a_sessions_approve_of_an_ordinary_task_merges_as_before() {
    let (_w, id) = reviewed(false);
    as_session(|| approve(&id, None, false)).unwrap();
    assert_eq!(settle(&id).s("stage"), "done");
}
#[test]
fn a_task_with_no_class_or_one_that_cannot_be_read_is_risky_to_a_session() {
    for class in [Value::Null, json!({ "class": 3 })] {
        let (w, id) = reviewed(false);
        sw::store::tasks::reopen(&id, |t| { t.put("risk", class.clone()); Ok(sw::store::tasks::Change::Write) }).unwrap();
        refused(&w, &id);
    }
}
