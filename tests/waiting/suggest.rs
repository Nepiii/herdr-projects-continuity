//! An agent that waits for you may suggest the answer it recommends (`report --suggest`): the board shows it, and
//! ctrl+y sends it to the agent as if you had typed it; the wait's end ends it.
use super::{at_work, pane, reported, says};
use crate::common;
use common::*;
use serde_json::json;
use sw::board::keys::key_name;
use sw::json::*;

#[test]
fn ctrl_y_sends_the_answer_the_agent_suggests_and_the_suggestion_ends_with_the_wait() {
    let w = world();
    let (id, file) = at_work(&w, false, 1);
    let a = sw::cli::flags::parse(&["report", &id, "--state", "blocked", "--motif", "regle-metier", "--msg", "Should the old settings file be removed", "--suggest", "Yes, remove it", "--question", "Should I remove the old settings file?", "--pourquoi", "It has been replaced."].map(String::from));
    sw::cli::tasks::command("report", &a).unwrap_or_else(|e| panic!("report: {}", e.msg));
    assert_eq!(task(&id).at("suggest").s("text"), "Yes, remove it", "the command line takes it");
    // Said from its own pane: its turn's end is a wait, not a finish.
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), motif: Some("regle-metier".into()), msg: "Should the old settings file be removed".into(), suggest: "Yes, remove it".into(), own: "agent", ..Default::default() }).unwrap();
    assert_eq!(task(&id).at("blocked").at("suggest").s("text"), "Yes, remove it");
    // Its turn ends: it waits, and keeps the suggestion through that (finish/waiting.rs).
    says(&file, task(&id).at("blocked").i("at") + 1, "Asked about the old settings file.");
    pane(&w, &id, "done", true); reported(&id, &file);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.at("suggest").s("text")), ("asks", "Yes, remove it"), "{}", t.at("failure"));
    let mut b = common::board::open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    let text = b.screen(140).join("\n");
    assert!(text.contains(&format!("{} send the answer its agent suggests", key_name("suggested"))), "{text}");
    assert!(text.contains("“Yes, remove it”") && text.contains(&format!("{} sends it", key_name("suggested"))), "the panel shows what it sends: {text}");
    // Its line in the ? menu says what it sends, and picking it sends it.
    let items = sw::board::update::menu::items(&b.s);
    let line = items.iter().find(|i| i.id == sw::board::keys::K::Suggested).map(|i| i.label.clone()).unwrap_or_default();
    assert_eq!(line, "yes to the suggestion: send “Yes, remove it”", "{:?}", items.iter().map(|i| &i.label).collect::<Vec<_>>());
    w.script(json!({ "worker": [{ "status": "working" }] }));
    b.press(&["ctrl+y"]);
    assert!(b.s.ask.is_none(), "your own answer goes at once, as a reply does");
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    assert!(!t.b("suggest"), "the wait is over, and its suggestion with it");
    let sent = prompts(&w, t.at("link").s("pane"));
    assert!(sent.iter().any(|m| m.contains("Yes, remove it")), "{sent:?}");
}

#[test]
fn without_a_suggestion_ctrl_y_is_not_the_boards_and_a_report_without_one_has_none() {
    let w = world();
    let (id, _) = at_work(&w, false, 1);
    let rep = |suggest: &str| sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), motif: Some("regle-metier".into()), msg: "Which one".into(), suggest: suggest.into(), own: "agent", ..Default::default() }).unwrap();
    assert_eq!(rep("The first").at("suggest").s("text"), "The first");
    assert!(!rep("").b("suggest"), "a new wait has its own suggestion, or none");
    // A later wait the board started by itself (other words, no report): the old answer is not its answer.
    rep("The first");
    assert_eq!(sw::board::update::suggest::of(&row(&id)).as_deref(), Some("The first"));
    sw::store::tasks::update(&id, |t| { t.put("msg", "Conflict with main"); Ok(sw::store::tasks::Change::Write) }).unwrap();
    assert_eq!(sw::board::update::suggest::of(&row(&id)), None);
    rep("");
    let mut b = common::board::open(&w.root, 40);
    b.s.sel = id.clone(); b.load();
    assert!(!b.screen(140).join("\n").contains(&key_name("suggested")));
    assert!(!sw::board::update::menu::items(&b.s).iter().any(|i| i.id == sw::board::keys::K::Suggested), "no line where it does nothing");
    b.press(&["ctrl+y"]);
    assert!(b.s.ask.is_none());
    assert_eq!(b.s.value(), "");
    assert_eq!(task(&id).s("stage"), "asks", "nothing was sent");
}

#[test]
fn decision_buttons_send_jeans_words_and_keep_the_agents_new_reply_under_the_question() {
    for (button, words) in [
        ("[ Oui ]", "Read the export."),
        ("[ Non ]", "non"),
        ("[ Répondre autre chose… ]", "Read only the first row.\nSave the rest."),
    ] {
        let w = world();
        let (id, file) = at_work(&w, false, 1);
        common::pilot::in_pane(&w, task(&id).at("link").s("pane"));
        common::pilot::ok(&["report", &id, "--state", "blocked", "--motif", "regle-metier",
            "--question", "Read the export?", "--suggest", "Read the export.", "--pourquoi", "It is complete."]);
        let asked_at = sw::clock::now();
        says(&file, asked_at - 1000, "An older answer.");
        pane(&w, &id, "done", true);
        reported(&id, &file);
        settle(&id);
        common::pilot::in_pane(&w, "");

        let mut b = common::board::open(&w.root, 30);
        b.s.show = sw::board::update::shows::NEEDS;
        b.s.sel = id.clone();
        b.cols = 60;
        b.load();
        b.press(&["enter"]);
        assert!(!b.text().contains("An older answer."));
        let lines = b.lines();
        let (y, line) = lines.iter().enumerate().find(|(_, line)| line.contains(button)).unwrap();
        let x = sw::text::width(&line[..line.find(button).unwrap()]);
        w.script(json!({ "worker": [{ "status": "working" }] }));
        let fx = sw::board::update::update(&mut b.s, sw::board::update::Event::Click { x: x as u16, y: y as u16 });
        b.run(fx);
        if button.contains("autre") {
            assert!(b.text().contains("Message de Jean"));
            assert_eq!(task(&id).s("stage"), "asks", "opening the editor sends nothing");
            b.paste(words);
            b.press(&["enter"]);
        }
        let t = settle(&id);
        assert_eq!(t.s("stage"), "working");
        let sent = prompts(&w, t.at("link").s("pane"));
        let expected = format!("Message de Jean :\n> {}", words.replace('\n', "\n> "));
        assert!(sent.iter().any(|m| m.starts_with(&expected)), "{sent:?}");
        assert_eq!(t.at("answeredQuestion").s("text"), "Read the export?");

        sw::clock::advance(1000);
        says(&file, sw::clock::now(), "The export is available.");
        b.load();
        assert_eq!(b.s.sel, id, "the question stays open after leaving Needs you");
        let detail = b.text();
        for (a, z) in [("Read the export?", "The export is available."), ("The export is available.", "JE RECOMMANDE")] {
            assert!(detail.find(a).unwrap() < detail.find(z).unwrap(), "{detail}");
        }
        assert!(!detail.contains("[ Oui ]") && !detail.contains("An older answer."), "{detail}");
    }
}

#[test]
fn a_decision_cannot_answer_the_next_report_even_when_the_clock_and_words_match() {
    let w = world();
    let (id, _) = at_work(&w, false, 1);
    common::pilot::in_pane(&w, task(&id).at("link").s("pane"));
    sw::clock::set(Some(sw::clock::now()));
    let report = |suggest| common::pilot::ok(&["report", &id, "--state", "blocked", "--motif", "regle-metier",
        "--question", "Read the export?", "--suggest", suggest, "--pourquoi", "The export is complete."]);
    report("Read all of it.");
    let old = task(&id).at("question").clone();
    report("Read only the first row.");
    common::pilot::in_pane(&w, "");
    let before = task(&id);
    let old_reply = sw::board::job::Job::Decision { id: id.clone(), text: "Read all of it.".into(), question: old };
    assert!(!sw::board::job::run(old_reply).ok);
    assert_eq!(task(&id), before);
    assert!(!prompts(&w, before.at("link").s("pane")).iter().any(|p| p.contains("Read all of it.")));
}

#[test]
fn the_web_decision_sends_non_and_keeps_the_answered_question_open() {
    let w = world();
    let (id, file) = at_work(&w, false, 1);
    common::pilot::in_pane(&w, task(&id).at("link").s("pane"));
    common::pilot::ok(&["report", &id, "--state", "blocked", "--motif", "regle-metier",
        "--question", "Read the export?", "--suggest", "Read it.", "--pourquoi", "It is complete."]);
    pane(&w, &id, "done", true);
    reported(&id, &file);
    settle(&id);
    common::pilot::in_pane(&w, "");

    let web = |call, args| common::board::web(&w, call, args);
    web("show", json!({ "n": 2 }));
    let opened = web("pick", json!({ "id": id, "open": true }));
    let decision = opened.at("panel").at("decision");
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let answered = web("decision", json!({ "id": id, "answer": "no", "question": decision.s("question"), "version": decision.i("version") }));
    assert!(answered.at("panel").at("decision").b("answered"), "{answered}");
    assert_eq!(answered.at("panel").at("decision").s("question"), "Read the export?");
    let t = settle(&id);
    assert!(prompts(&w, t.at("link").s("pane")).iter().any(|m| m.starts_with("Message de Jean :\n> non")));
}

#[test]
fn a_refused_decision_keeps_the_question_and_records_an_answer_only_on_retry() {
    use std::{cell::Cell, rc::Rc};
    use sw::herdr::cli::{Fake, Ran, fake, set_fake};

    struct Refuses { inner: Rc<dyn Fake>, code: Cell<&'static str>, prompts: Cell<usize> }
    impl Fake for Refuses {
        fn run(&self, args: &[String], input: &str) -> Ran {
            if args.first().is_some_and(|a| a == "agent") && args.get(1).is_some_and(|a| a == "prompt") {
                self.prompts.set(self.prompts.get() + 1);
                if !self.code.get().is_empty() {
                    let stdout = json!({"error": {"code": self.code.get(), "message": "Agent exited before prompt delivery (fixture)."}}).to_string();
                    return Ran { status: 1, stdout, stderr: String::new() };
                }
            }
            self.inner.run(args, input)
        }
    }

    let w = world();
    let (id, file) = at_work(&w, false, 1);
    common::pilot::in_pane(&w, task(&id).at("link").s("pane"));
    common::pilot::ok(&["report", &id, "--state", "blocked", "--motif", "regle-metier",
        "--question", "Consulter la sauvegarde ?", "--suggest", "Lire la sauvegarde.", "--pourquoi", "Elle est prête."]);
    pane(&w, &id, "done", true);
    reported(&id, &file);
    settle(&id);
    common::pilot::in_pane(&w, "");

    let web = |call, args| common::board::web(&w, call, args);
    web("show", json!({ "n": 2 }));
    let opened = web("pick", json!({ "id": id, "open": true }));
    let decision = opened.at("panel").at("decision");
    let request = json!({ "id": id, "answer": "other", "text": "Transmettre la vérification ABC.",
        "question": decision.s("question"), "version": decision.i("version") });
    let before = task(&id);
    let measures = std::fs::read(sw::store::measures::file()).unwrap();
    let pipe = Rc::new(Refuses { inner: fake().unwrap(), code: Cell::new("agent_not_found"), prompts: Cell::new(0) });
    set_fake(Some(pipe.clone()));
    for (attempt, code) in ["agent_not_found", "agent_blocked"].into_iter().enumerate() {
        pipe.code.set(code);
        let failed = web("decision", request.clone());
        assert_eq!(pipe.prompts.get(), attempt + 1);
        assert_eq!(task(&id), before, "a refused prompt leaves the same open question");
        assert_eq!(std::fs::read(sw::store::measures::file()).unwrap(), measures);
        assert!(sw::store::inbox::pending_text(&id).is_empty(), "a refused decision is retried by Jean");
        assert!(!failed.at("panel").at("decision").b("answered"), "{failed}");
        assert_eq!(failed.at("panel").at("decision").s("delivery"), "failed");
    }
    pipe.code.set("");
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let accepted = web("decision", request);
    assert!(accepted.at("panel").at("decision").b("answered"), "{accepted}");
    let got = prompts(&w, before.at("link").s("pane"));
    assert_eq!(got.iter().filter(|p| p.as_str() == "Message de Jean :\n> Transmettre la vérification ABC.").count(), 1, "{got:?}");
}

#[test]
fn an_accepted_prompt_does_not_resolve_a_new_question_reported_during_delivery() {
    let w = world();
    let (id, _) = at_work(&w, false, 1);
    let report = |id: &str, question| common::pilot::ok(&["report", id, "--state", "blocked", "--motif", "regle-metier",
        "--question", question, "--suggest", "Read it.", "--pourquoi", "It is complete."]);
    report(&id, "Read the export?");
    let old = task(&id).at("question").clone();
    let task_id = id.clone();
    common::agents::ON_PROMPT.with(|f| *f.borrow_mut() = Some(Box::new(move || {
        report(&task_id, "Read the newer export?");
    })));
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let done = sw::board::job::run(sw::board::job::Job::Decision { id: id.clone(), text: "Read it.".into(), question: old });
    assert!(done.ok, "{done:?}");
    let t = task(&id);
    assert_eq!(t.s("stage"), "asks");
    assert_eq!(t.at("question").s("text"), "Read the newer export?");
    assert!(!t.b("answeredQuestion"));
}
