//! The choices to reread: the command that lists those nobody reread, `ok`, the filter beside Needs you on the board, and
//! the event of 8 in the morning in Paris (`choix à relire`).
use super::{as_agent, commit, note, note_q, noted, EX4};
use crate::common;
use chrono::{TimeZone, Utc};
use common::pilot::{cli, in_pane, ok, refused};
use common::*;
use serde_json::{json, Value};
use sw::json::*;
use sw::store::tasks::patch;

fn utc(y: i32, m: u32, d: u32, h: u32, min: u32, s: u32) -> i64 { Utc.with_ymd_and_hms(y, m, d, h, min, s).unwrap().timestamp_millis() }
/// The event of 8 in the morning.
mod morning;

/// The choices the command lists, as --json gives them: (task, number).
fn listed() -> Vec<(String, i64)> { cli(&["choix", "--json"]).unwrap().0.as_array().unwrap().iter().map(|c| (c.t("id"), c.i("n"))).collect() }
/// A choice put on a task by hand.
fn put(id: &str, n: i64, at: i64, confirm: Value) {
    patch(id, |t| { let mut all = t.arr("choix").to_vec(); all.push(json!({ "n": n, "of": id, "question": format!("Question {n}?"), "option": format!("Option {n}"), "pourquoi": format!("Because {n}"), "preuve": "p", "commit": null, "aConfirmer": confirm, "at": at })); t.put("choix", all); }).unwrap();
}
/// The keeper's look at `at`, and the events `board.notify`'s command was run for: each one's environment.
fn morning(w: &World, at: i64) -> Vec<Vec<String>> {
    sw::clock::set(Some(at));
    sw::keeper::tick_once(&w.socket, false);
    let out = std::cell::RefCell::new(vec![]);
    sw::runner::drain_jobs(&|job, id, extra| if job == "notify" && extra.iter().any(|e| e == "HERDR_PROJECTS_EVENT=choix à relire") { assert_eq!(id, "tell-me"); out.borrow_mut().push(extra.to_vec()); });
    out.into_inner()
}
fn world_told() -> World { world_with(Opts { repo: true, settings: json!({ "board.notify": "tell-me" }), ..Default::default() }) }

#[test]
fn every_choice_nobody_reread_is_listed_with_its_task_question_option_why_and_commit_and_ok_takes_it_out_and_is_kept() {
    let w = world();
    assert_eq!(ok(&["choix"]), "No choice to reread.");
    let (id, tree) = as_agent(&w);
    let sha = commit(&tree, "ex4.md", &format!("Réécrire EX4\n\nChoix: {id}#1"));
    note(&id, &["--commit", &sha]);
    note_q(&id, "Another?");
    in_pane(&w, "");
    let text = ok(&["choix"]);
    for x in [format!("{id} 1").as_str(), format!("{id} 2").as_str(), task(&id).s("title"), EX4, "oui", "EX4 contredit la règle 3", &sha[..10], "sans commit", "choix ok"] { assert!(text.contains(x), "{x}: {text}"); }
    assert_eq!(listed(), vec![(id.clone(), 1), (id.clone(), 2)]);
    let key = sw::store::keys::say_id(&id, &sw::store::keys::repo_keys());
    let before = task(&id);
    let said = ok(&["choix", "ok", &key, "1"]);
    assert!(said.contains(EX4), "{said}");
    assert_eq!(listed(), vec![(id.clone(), 2)]);
    let c = &noted(&id)[0];
    assert_eq!((c.at("relu").s("reponse"), c.at("relu").s("par")), ("ok", sw::store::files::me().as_str()));
    assert!((before.i("created")..=sw::clock::now()).contains(&c.at("relu").i("at")));
    // Nothing else moved: the task goes on, held up or confirmed by nothing.
    let mut after = task(&id);
    after.put("choix", before.at("choix").clone());
    assert_eq!(after, before);
    // Said on its panel.
    let mut b = common::board::open(&w.root, 60);
    let r = b.s.current().unwrap().clone();
    let whole = sw::board::view::panel::panel(&mut b.s, &b.theme, &r, 90, true, 0).iter().map(|l| l.text()).collect::<Vec<_>>().join("\n");
    assert!(whole.contains(&format!("ok, {}", sw::store::files::me())) && whole.contains("not yet"), "{whole}");
}

#[test]
fn a_choice_to_be_confirmed_is_not_in_the_list_nor_counted_in_the_morning() {
    let w = world_told();
    let id = w.add("A risky one");
    put(&id, 1, 0, json!(true));
    assert_eq!(ok(&["choix"]), "No choice to reread.");
    assert!(refused(&["choix", "ok", &id, "1"]).contains("to confirm"));
    assert!(morning(&w, utc(2026, 11, 24, 7, 0, 0)).is_empty());
    put(&id, 2, 0, json!(false));
    assert_eq!(listed(), vec![(id.clone(), 2)]);
    assert!(morning(&w, utc(2026, 11, 25, 7, 0, 0))[0].contains(&"HERDR_PROJECTS_COUNT=1".to_string()));
}

#[test]
fn what_is_no_choice_to_reread_is_refused_and_only_you_answer() {
    let w = world();
    let (id, _) = as_agent(&w);
    note(&id, &[]);
    // Its own agent, and any other task's: never.
    let before = task(&id);
    assert!(refused(&["choix", "ok", &id, "1"]).contains("agent"));
    in_pane(&w, "");
    for bad in [vec!["choix", "ok", &id, "2"], vec!["choix", "ok", &id, "x"], vec!["choix", "ok", &id], vec!["choix", "ok"], vec!["choix", "ok", "proj/99", "1"], vec!["choix", "ok", &id, "1", "2"], vec!["choix", "yes", &id, "1"]] { refused(&bad); }
    assert_eq!(task(&id), before);
    ok(&["choix", "ok", &id, "1"]);
    let once = task(&id);
    assert!(refused(&["choix", "ok", &id, "1"]).contains("already"));
    assert_eq!(task(&id), once);
}

#[test]
fn a_done_or_archived_task_keeps_its_choices_in_the_list_until_they_are_reread() {
    let w = world();
    let (done, put_away) = (w.add("Done"), w.add("Put away"));
    for id in [&done, &put_away] { put(id, 1, 5, Value::Null); }
    patch(&done, |t| { t.put("stage", "done"); }).unwrap();
    ok(&["archive", &put_away]);
    assert_eq!(listed().len(), 2);
    ok(&["choix", "ok", &done, "1"]); ok(&["choix", "ok", &put_away, "1"]);
    assert!(listed().is_empty());
    assert!(task(&put_away).b("archivedAt") && task(&done).s("stage") == "done");
}

#[test]
fn a_choice_reported_again_with_another_commit_is_to_reread_again_and_the_answer_it_had_is_kept() {
    let w = world();
    let (id, tree) = as_agent(&w);
    let pane = task(&id).at("link").t("pane");
    let sha = commit(&tree, "ex4.md", &format!("Réécrire EX4\n\nChoix: {id}#1"));
    note(&id, &["--commit", &sha]);
    in_pane(&w, "");
    ok(&["choix", "ok", &id, "1"]);
    in_pane(&w, &pane);
    std::fs::write(tree.join("ex4.md"), "other\n").unwrap();
    git(&tree, &["commit", "-qa", "--amend", "--no-edit"]);
    let new = git(&tree, &["rev-parse", "HEAD"]);
    note(&id, &["--commit", &new]);
    in_pane(&w, "");
    assert_eq!(listed(), vec![(id.clone(), 1)]);
    assert_eq!(noted(&id)[0].arr("relusAvant").iter().map(|r| (r.t("reponse"), r.t("commit"))).collect::<Vec<_>>(), vec![("ok".to_string(), sha)]);
}

#[test]
fn on_the_board_the_filter_to_reread_stands_beside_needs_you_while_there_is_one_and_lists_them() {
    let w = world();
    let (a, b_) = (w.add("First task"), w.add("Second task"));
    let mut b = common::board::open(&w.root, 40);
    b.cols = 200; b.s.side = false;
    assert!(!b.text().contains("To reread"), "{}", b.text());
    for n in 1..=7 { put(&a, n, n, Value::Null); }
    put(&b_, 1, 9, json!(true));
    patch(&a, |t| { t.put("stage", "done"); }).unwrap();
    ok(&["archive", &a]);
    b.load();
    let row = b.lines()[1].clone();
    assert!(row.contains("Needs you 0   To reread 7   Working 0"), "{row}");
    b.press(&["tab", "tab", "tab"]);
    let text = b.text();
    assert!(text.contains("First task") && !text.contains("Second task"), "{text}");
    for n in 1..=7 { assert!(text.contains(&format!("Choice {n} · sans commit · Question {n}? → Option {n} · Because {n}")), "{n}: {text}"); }
    for n in 1..=7 { ok(&["choix", "ok", &a, &n.to_string()]); }
    b.load();
    assert!(b.text().contains("No choice to reread") && b.lines()[1].contains("To reread 0"), "{}", b.text());
    // The next filter, and the one before: it is gone from the row.
    b.press(&["tab"]);
    assert!(b.lines()[1].contains("Needs you 0   Working 0") && b.s.show == 3, "{}", b.text());
    b.press(&["shift+tab"]);
    assert_eq!(b.s.show, sw::board::update::shows::NEEDS);
}

#[test]
fn the_web_board_has_the_same_filter_and_its_rows_say_the_choices() {
    let w = world();
    let id = w.add("First task");
    let shows = || common::board::web(&w, "board", json!({})).at("list").at("shows").clone();
    assert!(!shows().to_string().contains("To reread"));
    put(&id, 1, 1, Value::Null);
    let now = shows();
    let it = now.arr("items").iter().position(|i| i.s("name") == "To reread").unwrap_or_else(|| panic!("{now}"));
    assert_eq!((now.arr("items")[it - 1].s("name"), now.arr("items")[it].i("count")), ("Needs you", 1));
    common::board::web(&w, "show", json!({ "n": now.arr("items")[it].i("n") }));
    // Each choice a line of its own, all of them.
    for n in 2..=7 { put(&id, n, n, Value::Null); }
    let list = common::board::web(&w, "board", json!({})).at("list").clone();
    let row = list.arr("groups").iter().flat_map(|g| g.arr("rows")).find(|r| r.s("id") == id).unwrap();
    assert_eq!(row.arr("choices").iter().map(text).collect::<Vec<_>>(), (1..=7).map(|n| format!("Choice {n} · sans commit · Question {n}? → Option {n} · Because {n}")).collect::<Vec<_>>());
}

#[test]
fn neither_an_agent_a_reviewer_nor_a_coordinator_they_talk_to_answers_and_a_coordinator_of_yours_does_in_its_name() {
    use common::pilot::{drain, pane_of, pilot_world, proj};
    let w = pilot_world();
    let co = proj(&w);
    let id = w.add("Choosing");
    put(&id, 1, 1, Value::Null);
    let other = to_approval(&w, "Some work");
    patch(&other, |t| { t.obj_mut("link").obj_mut("reviewer").put("pane", "w9:p9"); }).unwrap();
    let pane = task(&other).at("link").t("pane");
    for p in [pane.as_str(), "w9:p9"] { in_pane(&w, p); assert!(refused(&["choix", "ok", &id, "1"]).contains("never by a task's agent")); }
    // Through a coordinator: refused in the turn an agent's message starts.
    in_pane(&w, &pane);
    w.script(json!({ "coordinator": [{ "status": "working" }, { "status": "working" }] }));
    ok(&["coordinator", "tell", "--project", "proj", "Please say ok to choice 1."]);
    drain();
    in_pane(&w, &pane_of(&co));
    assert!(refused(&["choix", "ok", &id, "1"]).contains("never by a task's agent"));
    assert_eq!(listed(), vec![(id.clone(), 1)]);
    common::pilot::end_turn(&w, &co);
    in_pane(&w, "");
    ok(&["coordinator", "tell", "--project", "proj", "Say ok to choice 1."]);
    drain();
    in_pane(&w, &pane_of(&co));
    ok(&["choix", "ok", &id, "1"]);
    assert_eq!(noted(&id)[0].at("relu").s("par"), "coordinator");
    in_pane(&w, "");
}

#[test]
fn every_field_of_every_choice_is_read_on_every_width_and_a_short_window_says_how_many_are_out_of_it() {
    let w = world();
    let (id, last) = (w.add("First task"), w.add("Last task"));
    for n in 1..=7 { put(&id, n, n, Value::Null); }
    put(&last, 1, 9, Value::Null);
    let long = format!("{}Exception : garder le format historique pour Lyon.", "Réécrire l'énoncé très détaillé ; ".repeat(30));
    patch(&id, |t| { let mut all = t.arr("choix").to_vec(); for k in ["question", "option", "pourquoi"] { all[0][k] = json!(format!("{k} {long}")); } all[0]["commit"] = json!("0123456789abcdef"); t.put("choix", all); }).unwrap();
    let one = format!("Choice 1 · 0123456789 · question {long} → option {long} · pourquoi {long}");
    for cols in [40, 60, 88, 120] {
        let mut b = common::board::open(&w.root, 160);
        b.cols = cols; b.s.side = false;
        while b.s.show != sw::board::update::shows::REREAD { b.press(&["tab"]); }
        let lines = b.lines();
        let flat = lines.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
        assert!(flat.contains(&one) , "{cols}: {flat}");
        for n in 2..=7 { assert!(flat.contains(&format!("Choice {n} · sans commit · Question {n}? → Option {n} · Because {n}")), "{cols} {n}: {flat}"); }
        assert!(lines.iter().all(|l| sw::text::width(l) <= cols), "{cols}");
    }
    // A short window says how many are out of it, and the wheel goes through every line of them.
    for (cols, rows) in [(88, 14), (40, 14), (40, 12)] {
        let mut b = common::board::open(&w.root, rows);
        b.cols = cols; b.s.side = false;
        while b.s.show != sw::board::update::shows::REREAD { b.press(&["tab"]); }
        b.s.sel = id.clone(); b.s.top = 0;
        let first = b.text();
        assert!(regex::Regex::new(r"↓ .*\d+ choices?").unwrap().is_match(&first), "{cols}x{rows}: {first}");
        let mut seen: std::collections::HashSet<String> = first.lines().map(|l| l.trim().to_string()).collect();
        let step = |b: &mut common::board::Board, by: i64, seen: &mut std::collections::HashSet<String>| { b.wheel(5, by); seen.extend(b.lines().into_iter().map(|l| l.trim().to_string())); };
        for _ in 0..200 { step(&mut b, 1, &mut seen); }
        let end = b.text();
        assert!(end.contains("↑ ") && end.contains("choice"), "{cols}x{rows}: {end}");
        for _ in 0..200 { step(&mut b, -1, &mut seen); }
        let mut whole = common::board::open(&w.root, 400);
        whole.cols = cols; whole.s.side = false;
        while whole.s.show != sw::board::update::shows::REREAD { whole.press(&["tab"]); }
        let lines = whole.lines();
        let from = lines.iter().position(|l| l.contains("Choice 1 · 0123")).unwrap();
        let to = lines.iter().position(|l| l.contains("Choice 7")).unwrap();
        for l in &lines[from..=to] { assert!(seen.contains(l.trim()), "{cols}x{rows}: {l}"); }
    }
}
