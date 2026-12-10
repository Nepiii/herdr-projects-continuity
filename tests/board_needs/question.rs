//! A structured blocked report is validated before it can change the task, and is answered in the board.
use crate::common;
use common::{board, pilot::{ok, refused}, *};
use serde_json::json;
use sw::board::update::{Event, update};
use sw::json::*;

const QUESTION: &str = "Je relève le résultat de « lire » maintenant ?";
const ANSWER: &str = "Oui : il a fini depuis 2 jours.";
const PROOF: &str = "« installer » a réussi, 7 contrôles OK";

fn ask(id: &str, extra: &[&str]) -> Vec<String> {
    ["report", id, "--state", "blocked", "--motif", "regle-metier"]
        .into_iter().chain(extra.iter().copied()).map(str::to_owned).collect()
}

fn report(id: &str) {
    let args = ask(id, &["--question", QUESTION, "--suggest", ANSWER, "--pourquoi", PROOF,
        "--pourquoi=« lire » a tourné le 30/11, résultat non relevé"]);
    ok(&args.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn blocked_fields_reject_bad_format_before_mutating_and_accept_unicode_at_the_limits() {
    let w = world();
    let id = w.add("Check the format");
    let before = task(&id);
    let long_q = format!("{}?", "é".repeat(80));
    let long_why = "à".repeat(101);
    let valid_q = format!("{}?", "é".repeat(79));
    let valid_why = "à".repeat(100);
    for (parts, flag) in [
        (vec![], "--question"),
        (vec!["--question"], "--question"),
        (vec!["--question", &long_q, "--suggest", ANSWER, "--pourquoi", PROOF], "80"),
        (vec!["--question", "Faut-il y aller", "--suggest", ANSWER, "--pourquoi", PROOF], "?"),
        (vec!["--question", "Ça va ?\nOn y va ?", "--suggest", ANSWER, "--pourquoi", PROOF], "--question"),
        (vec!["--question", QUESTION, "--suggest", "", "--pourquoi", PROOF], "--suggest"),
        (vec!["--question", QUESTION, "--suggest", "oui\nnon", "--pourquoi", PROOF], "--suggest"),
        (vec!["--question", QUESTION, "--suggest", ANSWER], "--pourquoi"),
        (vec!["--question", QUESTION, "--suggest", ANSWER, "--pourquoi", ""], "--pourquoi"),
        (vec!["--question", QUESTION, "--suggest", ANSWER, "--pourquoi", &long_why], "100"),
        (vec!["--question", QUESTION, "--suggest", ANSWER, "--pourquoi", "un\ndeux"], "--pourquoi"),
        (vec!["--question", QUESTION, "--suggest", ANSWER, "--pourquoi", PROOF, "--pourquoi", PROOF, "--pourquoi", PROOF, "--pourquoi", PROOF], "3"),
    ] {
        let args = ask(&id, &parts);
        let why = refused(&args.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(why.contains(flag), "{args:?}: {why}");
        assert_eq!(task(&id), before);
    }
    let args = ask(&id, &["--question", &valid_q, "--suggest", ANSWER, "--pourquoi", &valid_why,
        "--pourquoi=Deux", "--pourquoi", "Trois"]);
    ok(&args.iter().map(String::as_str).collect::<Vec<_>>());
    let after = task(&id);
    assert_eq!(after.at("question").s("text"), valid_q);
    assert_eq!(after.at("question").at("pourquoi"), &json!([valid_why, "Deux", "Trois"]));
    assert_eq!(after.at("suggest").s("text"), ANSWER);
}

fn click(b: &mut board::Board, label: &str) {
    let lines = b.lines();
    let (y, line) = lines.iter().enumerate().find(|(_, l)| l.contains(label))
        .unwrap_or_else(|| panic!("Missing {label}:\n{}", lines.join("\n")));
    let x = sw::text::width(&line[..line.find(label).unwrap()]);
    let effects = update(&mut b.s, Event::Click { x: x as u16, y: y as u16 });
    b.run(effects);
}

#[test]
fn structured_wait_has_one_list_line_and_a_folded_detail_at_sixty_and_one_hundred_columns() {
    let w = world();
    let id = w.add("Requête Box · TCK-0003 intervention 02");
    ok(&["describe", &id, "Hidden description"]);
    report(&id);
    sw::clock::advance(2 * 24 * 60 * 60 * 1000);
    for width in [60, 100] {
        let mut b = board::open(&w.root, 24);
        b.cols = width;
        b.s.show = sw::board::update::shows::NEEDS;
        b.load();
        let list = b.lines();
        let line = list.iter().find(|l| l.contains("Je relève")).expect(&list.join("\n"));
        assert!(line.contains("PRJ-1") && line.contains("2 j"), "{line}");
        assert!(line.contains("regle-metier"), "{line}");
        assert!(!line.split('│').next().unwrap().contains("TCK-0003"), "{line}");
        assert_eq!(b.s.list_ids.iter().filter(|i| *i == &id).count(), 1);
        b.press(&["enter"]);
        let detail = b.text();
        let mut at = 0;
        for needle in ["TCK-0003", "QUESTION", QUESTION, "JE RECOMMANDE", ANSWER, "POURQUOI", PROOF,
            "Oui ]", "Non ]", "Répondre autre chose…", "▸ Détails"] {
            at += detail[at..].find(needle).unwrap_or_else(|| panic!("Missing {needle}:\n{detail}")) + needle.len();
        }
        assert!(!detail.contains("Hidden description"));
        click(&mut b, "▸ Détails");
        let expanded = b.text();
        assert!(expanded.contains("▾ Détails"), "{expanded}");
        b.wheel(5, 20);
        assert!(format!("{expanded}\n{}", b.text()).contains("Hidden description"), "{expanded}");
    }
}

#[test]
fn web_needs_your_decision_is_folded_and_uses_the_same_question_and_recommendation() {
    let w = world();
    let id = w.add("Requête Box");
    report(&id);
    let shown = board::web(&w, "show", json!({ "n": 2 }));
    let row = shown.at("list").arr("groups").iter().flat_map(|g| g.arr("rows"))
        .find(|r| r.s("id") == id).expect("task in Needs you");
    assert_eq!(row.at("decision").s("question"), QUESTION);
    let shown = board::web(&w, "pick", json!({ "id": id, "open": true }));
    let decision = shown.at("panel").at("decision");
    assert_eq!(decision.s("question"), QUESTION);
    assert_eq!(decision.s("suggest"), ANSWER);
    assert_eq!(decision.arr("pourquoi")[0], json!(PROOF));
    let error = board::web_as(&w, "test", "decision", json!({ "id": id, "role": "watch", "answer": "yes" })).unwrap_err();
    assert!(error.contains("only watch"));
    assert_eq!(task(&id).s("stage"), "asks");
}

#[test]
fn blocked_questions_accept_punctuation_before_the_final_question_mark() {
    let w = world();
    let id = w.add("Relancer le contact");
    for question in [
        "Je relance M. Dupont ?",
        "Je prends l’ex. 2, p. ex. le cas de M. Dupont ?",
        "Je prends p.\u{202f}ex. le relevé, etc., avant de lancer ?",
        "Je relis le dossier n° 12, les pièces, etc. ?",
        "J’ai relu le devis, les annexes, etc. Je peux publier ?",
        "Le dossier est prêt… Je lance la publication ?",
        "Faut-il joindre la réf. du devis ?",
        "Je déploie la version 1.2 ?",
        "Le fichier est prêt. Je le publie ?",
        "Attention ! On efface le fichier ?",
        "Ça va ? On y va ?",
    ] {
        let args = ask(&id, &["--question", question, "--suggest", ANSWER, "--pourquoi", PROOF]);
        ok(&args.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(task(&id).at("question").s("text"), question);
    }
}

#[test]
fn blocked_fields_reject_visually_empty_content_without_replacing_the_question() {
    let w = world();
    let id = w.add("Conserver la décision");
    report(&id);
    let before = task(&id);
    for blank in ["", " \u{202f}", "\u{200b}", " \u{a0}\u{200c}\u{200d}\u{2060}\u{feff}"] {
        let question = format!("{blank}?");
        for (q, suggestion, reason, flag) in [
            (question.as_str(), ANSWER, PROOF, "--question"),
            (QUESTION, blank, PROOF, "--suggest"),
            (QUESTION, ANSWER, blank, "--pourquoi"),
        ] {
            let args = ask(&id, &["--question", q, "--suggest", suggestion, "--pourquoi", reason]);
            let why = refused(&args.iter().map(String::as_str).collect::<Vec<_>>());
            assert!(why.contains(flag), "{args:?}: {why}");
            assert_eq!(task(&id), before, "{args:?}");
        }
    }
}

#[test]
fn yes_cannot_send_a_visually_empty_saved_recommendation() {
    let w = world();
    let id = w.add("Old report");
    report(&id);
    sw::store::tasks::patch(&id, |t| t.obj_mut("suggest").put("text", " \u{200b}\u{feff}")).unwrap();
    let before = task(&id);

    let shown = board::web(&w, "pick", json!({ "id": id, "open": true }));
    let decision = shown.at("panel").at("decision");
    assert_eq!(decision.s("suggest"), "");
    let result = board::web_as(&w, "test", "decision", json!({
        "id": id, "version": decision.i("version"), "question": QUESTION, "answer": "yes",
    }));
    assert!(result.is_err());

    let mut b = board::open(&w.root, 24);
    b.s.show = sw::board::update::shows::NEEDS;
    b.load();
    b.press(&["enter", "tab"]);
    let focused = sw::board::update::needs::detail(&b.s).unwrap().focus;
    assert_eq!(focused, Some(sw::board::update::needs::Button::No));
    click(&mut b, "[ Oui ]");
    assert_eq!(task(&id), before);
}
