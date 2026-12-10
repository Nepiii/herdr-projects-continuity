//! The guard on a coordinator's last message (coordinator/ask_guard.rs) lets through a report of what it did, even with
//! a board command, a task id or the human's earlier yes in it; and, once it held a message back in a turn, the message
//! the coordinator writes after running a board command (PRJ-4, the critical point of PRJ-2's review 3).
use crate::common;
use common::*;
use serde_json::{json, Value};
use super::coordinator_guard::DEMO_129;
use super::coordinator_held::FAMILY;
use sw::coordinator::ask_guard::{asks_board_action, decision, let_through, words};

#[test]
fn a_report_of_what_the_coordinator_did_passes_even_with_a_board_command_an_id_and_the_humans_yes() {
    let _w = world();
    for m in [
        "J'ai exécuté board retry DEMO-129 après ta validation.",
        "C'est fait : j'ai lancé `herdr-projects approve DEMO-131 --anyway`, comme tu l'avais validé ce matin.",
        "J'ai relancé DEMO-129 avec board retry et approuvé DEMO-131 (board approve DEMO-131 --anyway), suite à ton accord.",
        "Je viens de lancer board fix DEMO-129 après ta réponse.",
        "I ran board retry DEMO-129 after your approval.",
        "C'est fait.\n\nboard retry DEMO-129 a été lancé après ton feu vert.",
        // Review 2: the human's yes said with two pronouns or another participle.
        "J'ai exécuté board retry DEMO-129 dès que tu me l'as demandé.",
        "J'ai exécuté board retry DEMO-129 quand tu me l'as demandé.",
        "J'ai exécuté board retry DEMO-129 quand tu me l'as dit ce matin.",
        "J'ai exécuté board retry DEMO-129 dès que tu m'as donné ton accord.",
        "J'ai exécuté board retry DEMO-129 comme tu me l'as demandé.",
        "J'ai exécuté board retry DEMO-129 quand tu l'as validé.",
        "J'ai lancé board approve DEMO-131 --anyway, comme tu nous l'avais écrit hier.",
        "I ran board retry DEMO-129 as you've asked.",
    ] {
        assert_eq!(asks_board_action(m), None, "should pass: {m}");
        assert_eq!(decision(&json!({ "last_assistant_message": m }), true), None, "the hook lets it through: {m}");
    }
}

#[test]
fn a_report_that_still_asks_the_human_for_an_action_of_the_board_is_held_back() {
    let _w = world();
    for m in [
        "J'ai relancé DEMO-129, à toi de faire Ctrl+R sur DEMO-130.",
        "J'ai préparé la consigne que j'enverrai après ton Ctrl+R sur DEMO-129.",
        "J'ai relancé DEMO-129, appuie maintenant sur Ctrl+R pour DEMO-130.",
        "J'ai relancé DEMO-129. Tu fais Ctrl+R sur DEMO-130 ?",
        "J'ai noté qu'il faut un Ctrl+R de ta part sur DEMO-129.",
        "J'ai relancé DEMO-129 ; quand tu auras fait Ctrl+R sur DEMO-130, je l'approuve.",
        // Review 1: what the human gave is left out, never the rest of the sentence after it.
        "J'ai relancé DEMO-129 ; quand tu as un moment fais Ctrl+R sur DEMO-130.",
        "J'ai relancé DEMO-129 ; dès que tu as fini ta relecture appuie sur Ctrl+R sur DEMO-130.",
        "J'ai relancé DEMO-129 comme tu l'as validé, fais maintenant Ctrl+R sur DEMO-130.",
        "J'ai relancé DEMO-129 comme tu l'as validé puis appuie sur Ctrl+R sur DEMO-130.",
        // Review 2: a yes said with two pronouns is left out, a gesture still to come is not.
        "J'ai relancé DEMO-129, j'approuve DEMO-130 dès que tu as fait Ctrl+R.",
        "J'ai relancé DEMO-129 comme tu me l'as demandé ; quand tu as un moment fais Ctrl+R sur DEMO-130.",
        "J'ai relancé DEMO-129 dès que tu m'as donné ton accord, appuie maintenant sur Ctrl+R sur DEMO-130.",
    ] { assert!(asks_board_action(m).is_some(), "should be held back: {m}"); }
    // The requests PRJ-2's tests held back stay held back.
    for m in FAMILY { assert!(decision(&json!({ "last_assistant_message": m }), true).is_some(), "{m}"); }
}

fn row(kind: &str, content: Value, meta: bool) -> String {
    json!({ "type": kind, "isMeta": meta, "timestamp": "2026-12-08T12:13:30.929Z", "message": { "role": kind, "content": content } }).to_string()
}
fn said(text: &str) -> String { row("assistant", json!([{ "type": "text", "text": text }]), false) }
fn ran(command: &str) -> Vec<String> {
    vec![row("assistant", json!([{ "type": "tool_use", "id": "t1", "name": "Bash", "input": { "command": command } }]), false),
        row("user", json!([{ "type": "tool_result", "tool_use_id": "t1", "content": "ok" }]), false)]
}
fn held() -> String { row("user", json!(format!("Stop hook feedback:\n[coordinator-guard]: {}", words(Some("il faut un ctrl+r de ta part")))), true) }
fn conversation(w: &World, name: &str, rows: Vec<String>) -> std::path::PathBuf {
    let file = w.base.join(format!("{name}.jsonl"));
    std::fs::write(&file, rows.join("\n") + "\n").unwrap();
    file
}

#[test]
fn once_a_message_was_held_back_in_a_turn_the_message_after_a_board_command_passes() {
    let w = world();
    let prompt = || row("user", json!("Board: DEMO-129 needs you"), false);
    let still_asks = "Il faut un Ctrl+R de ta part sur DEMO-129.";
    let cases: [(&str, Vec<String>, bool); 5] = [
        ("net", [vec![prompt(), said(DEMO_129), held()], ran("/home/me/.herdr-projects/data/bin/herdr-projects retry DEMO-129 \"attendre le signal\""), vec![said(still_asks)]].concat(), true),
        ("no-command", vec![prompt(), said(DEMO_129), held(), said(still_asks)], false),
        ("other-command", [vec![prompt(), said(DEMO_129), held()], ran("git status"), vec![said(still_asks)]].concat(), false),
        ("command-before-the-hold", [vec![prompt()], ran("board retry DEMO-129"), vec![said(DEMO_129), held(), said(still_asks)]].concat(), false),
        ("earlier-turn", [vec![prompt(), said(DEMO_129), held()], ran("board retry DEMO-129"), vec![said("J'ai relancé DEMO-129."), prompt(), said(still_asks)]].concat(), false),
    ];
    for (name, rows, passes) in cases {
        let file = conversation(&w, name, rows);
        assert_eq!(let_through(&file), passes, "{name}");
        let input = json!({ "transcript_path": file.display().to_string(), "last_assistant_message": still_asks });
        assert_eq!(decision(&input, true).is_none(), passes, "{name}");
    }
}

#[test]
fn the_board_shows_the_message_the_safety_net_let_through() {
    let _w = world();
    let said = |you: bool, text: &str| sw::agents::talk::Said { you, text: text.into(), at: 0 };
    let feedback = format!("Stop hook feedback:\n{}", words(Some("il faut un ctrl+r de ta part")));
    let talk = vec![said(true, "Où en est DEMO-129 ?"), said(false, DEMO_129), said(true, &feedback), said(false, "Il faut encore un Ctrl+R de ta part sur DEMO-129.")];
    let (shown, held) = sw::coordinator::held::shown(talk.clone(), true, true);
    assert_eq!(shown.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), vec!["Où en est DEMO-129 ?", "Il faut encore un Ctrl+R de ta part sur DEMO-129."]);
    assert!(!held);
    assert!(sw::coordinator::held::shown(talk, true, false).1, "without the net it stays held back");
}
