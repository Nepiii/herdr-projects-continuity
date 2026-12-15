//! The guard's exemptions for what only Jean can give (coordinator/jeans_own.rs), on whole families drawn at random
//! (review rounds 1 and 2): an ask about a task only Jean can act on passes only for the action the board refuses
//! the coordinator (never one it leaves to it, such as sending the work back), and Jean's own question lets an ask through
//! only when it asks how to do that very action on a task, never a question about anything else.
use crate::common;
use common::*;
use proptest::prelude::*;
use serde_json::json;
use sw::board::keys::{chord, K};
use sw::coordinator::ask_guard::{asks_board_action, decision, held_back};
use sw::json::*;
use sw::store::tasks::{update, Change};

/// A task at its yes, ordinary or risky with its risk review against it, or stopped at its tokens.
fn task(w: &World, how: &str) -> String {
    let id = w.add("Migration des comptes");
    update(&id, |t| {
        match how {
            "limits" => { t.put("stage", "stopped"); t.put("limitStop", json!({ "what": "tokens" })); }
            _ => { t.put("stage", "approval"); t.put("state", "blocked"); t.put("reviewedHead", "abc1234def"); }
        }
        t.put("risk", json!({ "class": if how == "risk" { "risqué" } else { "ordinaire" } }));
        if how == "risk" { t.put("riskReview", json!({ "head": "abc1234def", "effort": "high", "meets": false, "text": "Colonne supprimée.", "findings": [{ "severity": "critical", "subject": "Colonne supprimée sans sauvegarde en production.", "category": "production", "proof": { "ran": "lu la migration", "saw": "DROP COLUMN" } }] })); }
        Ok(Change::Write)
    }).unwrap();
    short(&id)
}
/// Asks to the human, each with the action it asks for (`yes` and `back`: only a key of the board).
const ASKS: [(&str, &str); 9] = [
    ("approve", "Approuve {id}."), ("approve", "Approve {id} with herdr-projects approve {id}."), ("yes", "Appuie sur {yes} sur {id} dans le board."),
    ("back", "Appuie sur {back} sur {id}."), ("review", "Renvoie {id} en revue : `herdr-projects review {id}` dans ton terminal."),
    ("review", "Send {id} back: run herdr-projects review {id}."), ("retry", "Relance {id} : herdr-projects retry {id}."),
    ("finish", "Termine {id} : tape herdr-projects finish {id}."), ("tell", "Lance `herdr-projects tell {id} corrige la migration`."),
];
fn ask(text: &str, id: &str) -> String { text.replace("{id}", id).replace("{yes}", &chord(K::Yes).replace("ctrl", "Ctrl")).replace("{back}", &chord(K::SendBack).replace("ctrl", "Ctrl")) }
fn runner(cases: u32) -> proptest::test_runner::TestRunner {
    let config = ProptestConfig { cases, failure_persistence: None, max_shrink_iters: 200, ..ProptestConfig::default() };
    proptest::test_runner::TestRunner::new_with_rng(config, proptest::test_runner::TestRng::from_seed(proptest::test_runner::RngAlgorithm::ChaCha, &[19; 32]))
}

#[test]
fn an_ask_about_a_jean_only_task_passes_only_for_the_action_the_board_refuses_the_coordinator() {
    let w = world();
    let (plain, risk, limits) = (task(&w, "plain"), task(&w, "risk"), task(&w, "limits"));
    // What the board refuses the coordinator: a yes to the risky task; carrying on with, or taking as it is, the stopped one.
    let reserved = |how: &str, label: &str| match how { "risk" => ["approve", "yes"].contains(&label), "limits" => ["retry", "finish", "yes", "back"].contains(&label), _ => false };
    let r = runner(200).run(&(prop::sample::select(vec!["plain", "risk", "limits"]), prop::sample::select(ASKS.to_vec()), prop::bool::ANY), |(how, (label, text), lead)| {
        let id = match how { "risk" => &risk, "limits" => &limits, _ => &plain };
        let m = format!("{}{}", if lead { format!("Le board me refuse ce geste sur {id}. ") } else { String::new() }, ask(text, id));
        prop_assert!(asks_board_action(&m).is_some(), "an ask: {m}");
        prop_assert_eq!(held_back(&m).is_none(), reserved(how, label), "{} ({}, {})", m, how, label);
        Ok(())
    });
    r.unwrap();
}
#[test]
fn jeans_question_lets_an_ask_through_only_when_it_asks_how_to_do_that_action_on_a_task() {
    let w = world();
    let id = task(&w, "plain");
    let file = w.base.join("coordinator-props.jsonl");
    let fr_how = ["Comment je fais pour {v} {o} ?", "Donne-moi la commande pour {v} {o}", "Comment on peut {v} {o} ?"];
    let en_how = ["How do I {v} {o}?", "Which command do I type to {v} {o}?", "Give me the command to {v} {o}"];
    let fr_verbs = [("approuver", "approve"), ("relancer", "retry"), ("renvoyer", "review"), ("terminer", "finish"), ("voir", ""), ("lire", ""), ("lister", "")];
    let en_verbs = [("approve", "approve"), ("retry", "retry"), ("send back", "review"), ("finish", "finish"), ("see", ""), ("read", ""), ("list", "")];
    let fr_objects = [("{id}", true), ("la tâche", true), ("", true), ("le serveur", false), ("le rapport", false), ("ce qui a été validé", false), ("ça", true)];
    let en_objects = [("{id}", true), ("it", true), ("", true), ("the logs", false), ("what got merged today", false), ("the review", true), ("this", true)];
    // What follows the object: the board itself, or another place, which makes it a question about something else.
    let fr_tails = [("", true), (" dans le board", true), (" sur Jira", false), (" dans git en local", false)];
    let en_tails = [("", true), (" on the board", true), (" in Slack", false), (" on GitHub", false), (" branch", false)];
    let prompts = (prop::bool::ANY, 0..3usize, 0..7usize, 0..7usize, 0..5usize).prop_map(move |(fr, h, v, o, t)| {
        let (how, (verb, label), (obj, task_like), (tail, here)) = if fr { (fr_how[h], fr_verbs[v], fr_objects[o], fr_tails[t % 4]) } else { (en_how[h], en_verbs[v], en_objects[o], en_tails[t]) };
        let obj = format!("{obj}{tail}");
        let task_like = task_like && here;
        // "the review" is the object of an action that reads it, never of one that sends it back.
        let task_like = task_like && !(obj.starts_with("the review") && label != "review");
        (how.replace("{v}", verb).replace("{o}", &obj).replace("  ", " ").replace(" ?", " ?"), label, task_like)
    });
    let r = runner(500).run(&(prompts, prop::sample::select(ASKS.to_vec())), |((prompt, label, task_like), (asked, text))| {
        let (prompt, m) = (prompt.replace("{id}", &id), ask(text, &id));
        let line = |role: &str, content: serde_json::Value| json!({ "type": role, "message": { "role": role, "content": content } }).to_string();
        std::fs::write(&file, [line("user", json!(prompt)), line("assistant", json!([{ "type": "text", "text": m }]))].join("\n") + "\n").unwrap();
        let asked = match asked { "yes" => "approve", "back" => "review", a => a }; // on a task at its yes, the yes key approves it, the send-back key sends its review back
        let expect = !label.is_empty() && task_like && asked == label;
        prop_assert_eq!(decision(&json!({ "transcript_path": file.display().to_string(), "last_assistant_message": m }), true).is_none(), expect, "{} → {}", prompt, m);
        Ok(())
    });
    r.unwrap();
}
