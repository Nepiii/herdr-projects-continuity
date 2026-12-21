//! An agent that asks you, then opens a window of its own (a question with choices, a permission): herdr takes no text
//! while it is open ("… is blocked and requires interactive input"). That is a question, not a login, even filed as
//! `acces`: your answer, a retry or a fix closes the window (Esc) and goes in. A real login prompt is left as it was.
use super::{at_work, pane};
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

const WINDOW: &str = "Comment lire les dates TRUMSY ?\n❯ 1. Dans un en-tête\n  2. Dans le corps\n  3. Type something.\nEnter to select · Esc to cancel";
const TOKEN: &str = "Il me faut le token de l'API TRUMSY pour continuer.\n❯ 1. Coller le token\n  2. Type something.\nEnter to select · Esc to cancel";
const LOGIN: &str = "Select login method:\n❯ 1. Claude account with subscription\n  2. Anthropic Console account\nPlease run /login";

/// The agent asks (`--motif acces`), then a window opens in its pane with `screen` on it.
fn asks_in_a_window(w: &World, screen: &str, question: bool) -> String { asks_as(w, screen, question, "acces") }
fn asks_as(w: &World, screen: &str, question: bool, motif: &str) -> String { asks_with(w, screen, question, motif, "Passer les dates TRUMSY dans un en-tête ?") }
fn asks_with(w: &World, screen: &str, question: bool, motif: &str, msg: &str) -> String {
    let (id, _) = at_work(w, false, 3);
    if question {
        let a = ["report", &id, "--state", "blocked", "--motif", motif, "--msg", msg, "--question", msg, "--suggest", "Oui.", "--pourquoi", "Workers retire le corps d'un GET."];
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
fn refused_text(id: &str) -> String { sw::herdr::Herdr::new(None).agent_prompt(task(id).at("link").s("pane"), "hello").unwrap_err().message }

#[test]
fn a_window_of_the_agent_is_a_question_and_your_answer_closes_it_and_goes_in() {
    let w = world();
    let id = asks_in_a_window(&w, WINDOW, true);
    assert!(refused_text(&id).contains("is blocked and requires interactive input"), "{}", refused_text(&id));
    let t = task(&id);
    assert_eq!((t.s("stage"), t.s("kind")), ("asks", "question"), "a window that is no login is a question");
    assert_eq!((row(&id).s("state"), row(&id).s("kind")), ("blocked", "question"));
    let said = sw::actions::talk::reply(&id, "oui", "you").unwrap_or_else(|e| panic!("reply: {}", e.msg));
    assert_eq!(said.msg, "Sent to the agent");
    assert!(keys(&w, &id).contains(&"esc".to_string()), "the window was closed first: {:?}", keys(&w, &id));
    let sent = prompts(&w, task(&id).at("link").s("pane"));
    assert!(sent.last().is_some_and(|m| m.contains("oui")), "{sent:?}");
    assert_eq!(settle(&id).s("stage"), "working");
}

#[test]
fn a_retry_or_a_fix_closes_the_window_too() {
    for fix in [true, false] {
        let w = world();
        let id = asks_in_a_window(&w, WINDOW, false);
        assert_eq!(task(&id).s("kind"), "question");
        let said = if fix { sw::actions::finish_line::send_error_noted(&id, "Oui : passe par l'en-tête.") } else { sw::actions::finish_line::retry(&id) };
        let said = said.unwrap_or_else(|e| panic!("{fix}: {}", e.msg));
        assert!(said.msg.contains(&id), "{}", said.msg);
        assert!(keys(&w, &id).contains(&"esc".to_string()), "{fix}: {:?}", keys(&w, &id));
        let sent = prompts(&w, task(&id).at("link").s("pane"));
        let want = if fix { "Oui : passe par l'en-tête." } else { "Continue the task" };
        assert!(sent.last().is_some_and(|m| m.contains(want)), "{fix}: {sent:?}");
    }
}

#[test]
fn a_real_login_prompt_stays_a_login_for_you() {
    let w = world();
    let id = asks_in_a_window(&w, LOGIN, true);
    assert_eq!((task(&id).s("stage"), task(&id).s("kind")), ("asks", "auth"), "a login prompt is a login");
    let e = sw::actions::finish_line::send_error_noted(&id, "Go on.").unwrap_err();
    assert!(e.msg.contains("Login blockers need the human first"), "{}", e.msg);
    let e = sw::actions::talk::reply(&id, "oui", "you").unwrap_err();
    assert!(e.msg.contains("Non envoyé, réessayer") && e.msg.contains("requires interactive input"), "{}", e.msg);
    assert!(!keys(&w, &id).contains(&"esc".to_string()), "nothing closes a login prompt: {:?}", keys(&w, &id));
    assert_eq!((task(&id).s("stage"), task(&id).s("kind")), ("asks", "auth"));
}

#[test]
fn a_permission_it_asks_for_is_never_given_by_a_retry_or_a_fix() {
    for again in [true, false] {
        let w = world();
        let id = asks_as(&w, WINDOW, false, "irreversible");
        assert_eq!((task(&id).s("stage"), task(&id).s("kind")), ("asks", "permission"));
        let before = prompts(&w, task(&id).at("link").s("pane")).len();
        let said = if again { sw::actions::finish_line::retry(&id) } else { sw::actions::finish_line::send_error_noted(&id, "Oui, vas-y.") };
        assert!(said.is_err(), "{again}: a permission is yours: {:?}", said.map(|s| s.msg));
        assert_eq!(prompts(&w, task(&id).at("link").s("pane")).len(), before, "{again}: nothing was sent");
        assert!(!keys(&w, &id).contains(&"esc".to_string()), "{again}: its window stays: {:?}", keys(&w, &id));
        assert_eq!((task(&id).s("stage"), task(&id).s("kind")), ("asks", "permission"));
    }
}

/// A token, a password or an access asked for, in its window or in its report, is a secret only you give: never a
/// question an autopilot may answer by a reply, a retry or a fix.
#[test]
fn a_token_asked_in_its_window_or_its_report_stays_yours() {
    for (screen, msg) in [(TOKEN, "Passer les dates TRUMSY dans un en-tête ?"), (WINDOW, "Il me faut le mot de passe du compte TRUMSY ?")] {
        let w = world();
        let id = asks_with(&w, screen, false, "acces", msg);
        assert_eq!((task(&id).s("stage"), task(&id).s("kind")), ("asks", "auth"), "{msg}: stays a login");
        let e = sw::actions::finish_line::send_error_noted(&id, "Voici le token.").unwrap_err();
        assert!(e.msg.contains("Login blockers need the human first"), "{}", e.msg);
        assert!(!keys(&w, &id).contains(&"esc".to_string()), "{msg}: its window stays: {:?}", keys(&w, &id));
        assert_eq!(task(&id).s("kind"), "auth");
    }
}

/// The words of the conversation above the window (a real agent's last line) do not make it a login; a jeton asked for
/// in the window does.
#[test]
fn the_conversation_above_the_window_does_not_make_it_a_login_and_a_jeton_asked_for_does() {
    for (above, window, login) in [("⏺ Refining migration spec and Access requirements\n", WINDOW, false), ("⏺ Le jeton Cloudflare devient un secret GitHub.\n\n", WINDOW, false),
        ("", "Il me faut le jeton de l'API TRUMSY pour continuer.\n❯ 1. Coller le jeton\n  2. Type something.\nEsc to cancel", true)] {
        let w = world();
        let id = asks_in_a_window(&w, &format!("{above}{window}"), true);
        assert_eq!(task(&id).s("kind"), if login { "auth" } else { "question" }, "{above}{window}");
        let said = sw::actions::talk::reply(&id, "oui", "you");
        assert_eq!(said.is_ok(), !login, "{above}: {:?}", said.map(|s| s.msg).map_err(|e| e.msg));
        assert_eq!(keys(&w, &id).contains(&"esc".to_string()), !login, "{above}{window}");
    }
}

/// The program's own permission to edit a file whose diff holds a token is no login: your yes closes it and goes in.
#[test]
fn a_permission_whose_diff_holds_a_token_is_no_login() {
    let w = world();
    let edit = "⏺ Update(gateway.ts)\n\nEdit file\n gateway.ts\n  12 -  const body = req.body;\n  12 +  const token = req.headers['x-trumsy-token'];\nDo you want to make this edit to gateway.ts?\n❯ 1. Yes\n  2. No, and tell Claude what to do differently (esc)";
    let id = asks_in_a_window(&w, edit, true);
    assert_eq!(task(&id).s("kind"), "question");
    assert_eq!(sw::actions::talk::reply(&id, "oui", "you").map(|s| s.msg).map_err(|e| e.msg), Ok("Sent to the agent".into()));
    assert!(keys(&w, &id).contains(&"esc".to_string()));
}
