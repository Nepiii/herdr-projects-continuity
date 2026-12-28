//! A task that has waited for the human for `needsYou.escalateAfter` (5m) is told to this machine's coordinator, once per
//! wait, with its id, its question in one line and its agent's recommendation (escalate.rs, PRJ-115): by the keeper,
//! board open or closed, a conversation (chat only) too; what it may do with it by `approve.coordinator`; until it is
//! answered the task stands first in needs you. Never a wait a coordinator settles, another machine's task, or with
//! the setting at `none`.
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::coordinator::co::Co;
use sw::json::*;

fn pass(w: &World) { sw::escalate::pass(&w.socket, &sw::flow::live::board(true), sw::clock::now()); tick(w); }
fn top(w: &World) -> Co { Co::top(&w.socket) }
fn told(w: &World) -> Vec<String> { prompts_of(w, &top(w)).into_iter().filter(|p| p.contains("has waited for the human")).collect() }
/// Its agent's own question, with a recommendation, as `report --state blocked` files it.
fn asks(id: &str, q: &str, rec: &str) {
    sw::actions::filing::report(id, sw::actions::filing::Report { state: "blocked".into(), msg: q.into(), suggest: rec.into(), motif: Some("regle-metier".into()), own: "agent", ..Default::default() }).unwrap();
}

#[test]
fn a_question_unanswered_for_5_minutes_is_told_to_the_coordinator_once_with_its_id_question_and_recommendation() {
    let w = pilot_world();
    let id = w.add("Fix the login");
    asks(&id, "Sand or pebbles?", "Sand: it drains better.");
    pass(&w);
    assert!(told(&w).is_empty(), "too early: {:?}", told(&w));
    minutes(4); pass(&w);
    assert!(told(&w).is_empty());
    minutes(2); pass(&w);
    let said = told(&w);
    assert_eq!(said.len(), 1, "{said:?}");
    let tag = sw::store::keys::say_id(&id, &sw::store::keys::repo_keys());
    assert!(said[0].starts_with("Board:") && said[0].contains(&format!("{tag} (Fix the login) has waited for the human for 6m")), "{}", said[0]);
    assert!(said[0].contains("« Sand or pebbles? »") && said[0].contains("Its agent recommends: Sand: it drains better."), "{}", said[0]);
    assert!(said[0].contains("approve.coordinator is not yes: answer none of them"), "{}", said[0]);
    // Once per wait: told again only for a new question.
    end_turn(&w, &top(&w)); minutes(10); pass(&w); pass(&w);
    assert_eq!(told(&w).len(), 1);
    // Until it is answered it stands first in needs you.
    assert!(sw::escalate::first_in_line(&row(&id)));
    minutes(1);
    asks(&id, "Which colour?", "");
    end_turn(&w, &top(&w)); minutes(6); pass(&w);
    let said = told(&w);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[1].contains("« Which colour? »") && said[1].contains("Its agent gave no recommendation."), "{}", said[1]);
}

#[test]
fn under_approve_coordinator_yes_the_coordinator_is_told_to_answer_it_itself_and_its_rules_say_so() {
    let w = pilot_world();
    cli(&["set", "approve.coordinator", "yes"]).unwrap();
    let id = w.add("Pick the stones");
    asks(&id, "Sand or pebbles?", "Sand.");
    minutes(6); pass(&w);
    let said = told(&w);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("approve.coordinator is yes: answer yourself each one whose answer is yours to give under your rules (board tell <id> \"<answer>\")"), "{}", said[0]);
    let rules = sw::coordinator::rules::rules_of(&top(&w), "board");
    assert!(rules.contains("has waited for the human for"), "the rules name the message");
}

#[test]
fn a_chat_that_asks_is_told_too_never_one_at_rest_and_the_keeper_tells_it_with_the_board_closed() {
    let w = pilot_world();
    let id = w.add("Mac request · 20261127-veille");
    sw::store::tasks::set(&id, json!({ "stage": "asks", "kind": "question", "chatRun": true, "msg": "La demande est terminée. Je ferme la session ?" })).unwrap();
    let ended = w.add("Mac request · ended");
    sw::store::tasks::set(&ended, json!({ "stage": "asks", "kind": "question", "chatRun": true, "msg": "La demande est terminée. Tu peux fermer cette session." })).unwrap();
    minutes(6);
    // The keeper's tick, no board open.
    sw::keeper::tick_once(&w.socket, false);
    tick(&w);
    let said = told(&w);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("« La demande est terminée. Je ferme la session ? »") && !said[0].contains("Tu peux fermer"), "{}", said[0]);
}

#[test]
fn a_wait_the_coordinator_settles_another_machines_task_or_the_setting_at_none_tells_nothing() {
    let w = pilot_world();
    let failed = w.add("Check failed");
    sw::store::tasks::set(&failed, json!({ "stage": "failed", "failure": { "title": "The check failed" } })).unwrap();
    let others = w.add("On the VM");
    asks(&others, "Sand or pebbles?", "Sand.");
    minutes(6);
    let mut list = sw::flow::live::board(true);
    for t in list.iter_mut().filter(|t| t.s("id") == others) { t.put("host", "vm"); }
    sw::escalate::pass(&w.socket, &list, sw::clock::now()); tick(&w);
    assert!(told(&w).is_empty(), "{:?}", told(&w));
    cli(&["set", "needsYou.escalateAfter", "none"]).unwrap();
    let mine = w.add("Mine");
    asks(&mine, "Which colour?", "");
    minutes(60); pass(&w);
    assert!(told(&w).is_empty(), "{:?}", told(&w));
    cli(&["set", "needsYou.escalateAfter", "2m"]).unwrap();
    pass(&w);
    let said = told(&w);
    assert_eq!(said.len(), 1, "both waits of this machine past 2m, in one message: {said:?}");
    assert!(said[0].contains("2 tasks have waited for the human:\n- ") && said[0].contains("(On the VM)") && said[0].contains("(Mine)"), "{}", said[0]);
}

#[test]
fn many_old_waits_come_as_one_message_and_the_humans_last_words_stay_theirs() {
    let w = pilot_world();
    // The human spoke to it once.
    sw::coordinator::requests::send(&w.root, "hello", false, "", top(&w)).unwrap();
    tick(&w); end_turn(&w, &top(&w)); tick(&w);
    // Old conversations that ended long before this version, and one question.
    let ids: Vec<String> = (1..=4).map(|n| { let id = w.add(&format!("Mac request {n}")); sw::store::tasks::set(&id, json!({ "stage": "asks", "kind": "question", "chatRun": true, "msg": format!("Request {n} is done. Another one?") })).unwrap(); id }).collect();
    minutes(60 * 24 * 10);
    pass(&w);
    let said = told(&w);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Board: 4 tasks have waited for the human:") && ids.iter().all(|id| said[0].contains(&format!("{} (", sw::store::keys::say_id(id, &sw::store::keys::repo_keys())))), "{}", said[0]);
    assert_eq!(sw::coordinator::state::get(&top(&w)).unwrap().s("last"), "hello");
    end_turn(&w, &top(&w)); pass(&w); pass(&w);
    assert_eq!(told(&w).len(), 1, "told once");
}

#[test]
fn a_chat_answered_that_stops_again_is_a_new_wait_and_a_told_wait_stands_first_in_needs_you_on_the_board() {
    let w = pilot_world();
    let older = w.add("Older question");
    let chat = w.add("Mac request · veille");
    let stop = |msg: &str| sw::store::tasks::set(&chat, json!({ "stage": "asks", "kind": "question", "chatRun": true, "msg": msg })).unwrap();
    // Where each row stands in the list (its row, not the panel beside it, which names the selected task too).
    let order = |w: &World| { let mut b = common::board::open(&w.root, 40); b.load(); let lines = b.screen(140); let at = |what: &str| lines.iter().position(|l| l.split('│').next().unwrap_or("").contains(what)).unwrap_or(usize::MAX); (at("Mac request"), at("Older question"), lines.join("\n")) };
    stop("La demande est terminée. Autre chose ?");
    minutes(3);
    asks(&older, "Which colour?", "");
    // The chat has waited 6m, the question 3m: only the chat is told, and it stands first in needs you.
    minutes(3); pass(&w);
    assert_eq!(told(&w).len(), 1);
    let (c, o, text) = order(&w);
    assert!(c < o, "the told chat first: {text}");
    // The other way round: only the question told, it stands first.
    sw::store::tasks::set(&older, json!({ "escalated": sw::escalate::since(&row(&older)) })).unwrap();
    sw::store::tasks::set(&chat, json!({ "escalated": 0 })).unwrap();
    let (c, o, text) = order(&w);
    assert!(o < c, "the told question first: {text}");
    sw::store::tasks::set(&older, json!({ "escalated": 0 })).unwrap();
    sw::store::tasks::set(&chat, json!({ "escalated": sw::escalate::since(&row(&chat)) })).unwrap();
    // Answered: it works again; it stops again: a new wait, told again after its own 5 minutes.
    sw::store::tasks::set(&chat, json!({ "stage": "working" })).unwrap();
    minutes(1);
    stop("Fait. Autre chose ?");
    assert!(!sw::escalate::first_in_line(&row(&chat)));
    // 4m later the older question is past its 5m (told), the chat's new stop is not yet.
    end_turn(&w, &top(&w)); minutes(4); pass(&w);
    let said = told(&w);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[1].contains("« Which colour? »") && !said[1].contains("Autre chose"), "{}", said[1]);
    end_turn(&w, &top(&w)); minutes(2); pass(&w);
    let said = told(&w);
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[2].contains("« Fait. Autre chose ? »"), "{}", said[2]);
}
