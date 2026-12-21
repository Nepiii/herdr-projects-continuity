//! An agent that asks you, then opens a window of its own (a question with choices, a confirmation, a permission): herdr
//! takes no text while it is open ("… is blocked and requires interactive input"). A question filed without `acces`:
//! your answer, a retry or a fix closes that window (Esc) and goes in. A task filed as `acces`, or a login screen of the
//! program itself, is never made a question, whatever its words: it stays a login, for you, as before.
use super::{at_work, pane};
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

const WINDOW: &str = "Comment lire les dates TRUMSY ?\n❯ 1. Dans un en-tête\n  2. Dans le corps\n  3. Type something.\nEnter to select · Esc to cancel";
const LOGIN: &str = "Select login method:\n❯ 1. Claude account with subscription\n  2. Anthropic Console account";
const PLAIN: &str = "Passer les dates TRUMSY dans un en-tête ?";

/// The agent asks (`motif`, a structured question or not, `msg`), then a window opens in its pane with `screen` on it.
fn asks(w: &World, screen: &str, question: bool, motif: &str, msg: &str) -> String {
    let (id, _) = at_work(w, false, 3);
    if question {
        let a = ["report", &id, "--state", "blocked", "--motif", motif, "--msg", msg, "--question", PLAIN, "--suggest", "Oui.", "--pourquoi", "Workers retire le corps d'un GET."];
        sw::cli::tasks::command("report", &sw::cli::flags::parse(&a.map(String::from))).unwrap_or_else(|e| panic!("report: {}", e.msg));
    } else {
        sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), motif: Some(motif.into()), msg: msg.into(), own: "agent", ..Default::default() }).unwrap();
    }
    assert_eq!(task(&id).s("stage"), "asks");
    let p = task(&id).at("link").t("pane");
    w.patch(|s| for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["screen"] = json!(screen); } });
    pane(w, &id, "blocked", false);
    id
}
fn keys(w: &World, id: &str) -> Vec<String> {
    let p = task(id).at("link").t("pane");
    w.state().arr("panes").iter().find(|x| x.s("pane_id") == p).map(|x| strings(x.at("agent").at("keys"))).unwrap_or_default()
}
fn esc(w: &World, id: &str) -> bool { keys(w, id).contains(&"esc".to_string()) }
fn refused_text(id: &str) -> String { sw::herdr::Herdr::new(None).agent_prompt(task(id).at("link").s("pane"), "hello").unwrap_err().message }

#[test]
fn a_question_in_a_window_of_the_agent_gets_your_answer_after_the_window_is_closed() {
    // The conversation above (a real agent's last line) and the diff of a permission say nothing of the window.
    let edit = "⏺ Update(gateway.ts)\n\nEdit file\n gateway.ts\n  12 +  const token = req.headers['x-trumsy-token'];\nDo you want to make this edit to gateway.ts?\n❯ 1. Yes\n  2. No, and tell Claude what to do differently (esc)";
    for screen in [WINDOW.to_string(), format!("⏺ Refining migration spec and Access requirements\n{WINDOW}"), edit.to_string()] {
        let w = world();
        let id = asks(&w, &screen, true, "regle-metier", PLAIN);
        assert!(refused_text(&id).contains("is blocked and requires interactive input"), "{}", refused_text(&id));
        assert_eq!((row(&id).s("state"), row(&id).s("kind")), ("blocked", "question"));
        let said = sw::actions::talk::reply(&id, "oui", "you").unwrap_or_else(|e| panic!("reply: {}", e.msg));
        assert_eq!(said.msg, "Sent to the agent");
        assert!(esc(&w, &id), "the window was closed first: {:?}", keys(&w, &id));
        assert!(prompts(&w, task(&id).at("link").s("pane")).last().is_some_and(|m| m.contains("oui")));
        assert_eq!(settle(&id).s("stage"), "working");
    }
}

#[test]
fn a_retry_or_a_fix_closes_the_window_of_a_question_too() {
    for fix in [true, false] {
        let w = world();
        let id = asks(&w, WINDOW, false, "regle-metier", PLAIN);
        let said = if fix { sw::actions::finish_line::send_error_noted(&id, "Oui : passe par l'en-tête.") } else { sw::actions::finish_line::retry(&id) };
        let said = said.unwrap_or_else(|e| panic!("{fix}: {}", e.msg));
        assert!(said.msg.contains(&id), "{}", said.msg);
        assert!(esc(&w, &id), "{fix}: {:?}", keys(&w, &id));
        let want = if fix { "Oui : passe par l'en-tête." } else { "Continue the task" };
        assert!(prompts(&w, task(&id).at("link").s("pane")).last().is_some_and(|m| m.contains(want)), "{fix}");
    }
}

/// Filed as `acces`: a login, for you, whatever its words (a key named or none) and whatever window it opens.
#[test]
fn a_task_filed_as_acces_stays_yours_whatever_its_words() {
    for (msg, question) in [("Il me faut la clé SSH du serveur TRUMSY ?", true), (PLAIN, true), (PLAIN, false)] {
        let w = world();
        let id = asks(&w, WINDOW, question, "acces", msg);
        assert_eq!((task(&id).s("stage"), task(&id).s("kind")), ("asks", "auth"), "{msg}: stays a login");
        let e = sw::actions::finish_line::send_error_noted(&id, "Oui.").unwrap_err();
        assert!(e.msg.contains("Login blockers need the human first"), "{}", e.msg);
        let said = sw::actions::talk::reply(&id, "oui", "you").map(|s| s.msg);
        if question { assert!(said.as_ref().is_err_and(|e| e.msg.contains("Non envoyé, réessayer")), "{msg}: {:?}", said.map_err(|e| e.msg)); }
        else { assert!(said.as_ref().is_ok_and(|m| m.starts_with("queued")), "{msg}: {:?}", said.map_err(|e| e.msg)); }
        assert!(!esc(&w, &id), "{msg}: nothing closes its window: {:?}", keys(&w, &id));
    }
}

/// A login wait filed some other way (not `acces`) whose pane shows a choice of the agent: a question.
#[test]
fn a_login_wait_not_filed_as_acces_whose_window_is_a_choice_is_a_question() {
    let w = world();
    let id = asks(&w, WINDOW, false, "regle-metier", PLAIN);
    sw::store::tasks::update(&id, |t| { t.put("kind", "auth"); t.obj_mut("blocked").put("motif", serde_json::Value::Null); Ok(sw::store::tasks::Change::Write) }).unwrap();
    pane(&w, &id, "blocked", false);
    assert_eq!(task(&id).s("kind"), "question");
}

#[test]
fn a_login_screen_of_the_program_is_never_closed() {
    let w = world();
    let id = asks(&w, LOGIN, true, "regle-metier", PLAIN);
    let e = sw::actions::talk::reply(&id, "oui", "you").unwrap_err();
    assert!(e.msg.contains("Non envoyé, réessayer") && e.msg.contains("requires interactive input"), "{}", e.msg);
    assert!(!esc(&w, &id), "{:?}", keys(&w, &id));
}

#[test]
fn a_permission_it_asks_for_is_never_given_by_a_retry_or_a_fix() {
    for again in [true, false] {
        let w = world();
        let id = asks(&w, WINDOW, false, "irreversible", PLAIN);
        assert_eq!((task(&id).s("stage"), task(&id).s("kind")), ("asks", "permission"));
        let before = prompts(&w, task(&id).at("link").s("pane")).len();
        let said = if again { sw::actions::finish_line::retry(&id) } else { sw::actions::finish_line::send_error_noted(&id, "Oui, vas-y.") };
        assert!(said.is_err(), "{again}: a permission is yours: {:?}", said.map(|s| s.msg));
        assert_eq!(prompts(&w, task(&id).at("link").s("pane")).len(), before, "{again}: nothing was sent");
        assert!(!esc(&w, &id), "{again}: its window stays: {:?}", keys(&w, &id));
    }
}
