//! herdr's sidebar, a small copy of the board's row: at every stage an entry's three rows are the row's number and
//! title, who is on it and where it stands (with the row's review tag and pull request), and the row's numbers bare
//! (`8% 16m`, never "left"), never what the agent says, but why it waits for you; the reviewer's own entry, the time by
//! the minute, the tags, herdr's 80 characters, and the Coordinator's entry. While something runs on a task without its
//! agent: the `activity` token on its pane (check, tests, review, qa, ci, merge, setup) with when it began, none
//! while it waits for you, and row 2 says the stage's detail (the check's count and time, GitHub's checks by name); who
//! it waits for, in the `waiting` token (jean, coordinator, board, or none).
use crate::common;
use common::pilot::cli;
use common::*;
use serde_json::{json, Value};
use sw::board::state::State;
use sw::board::theme::Theme;
use sw::board::view::row::{row, row_layout};
use sw::flow::sidebar_entry::{coordinator_entry, entry_of, reviewer_entry, task_name, Entry, CAP};
use sw::json::*;
use sw::shown::row_says::{row_fields, sentence};
use sw::shown::states::as_row;
use sw::store::settings::lookup::Scope;
use crate::pull_requests_checks::pr_world;
use sw::actions::finish_line;

fn plain_words(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }
fn with(base: &Obj, more: Value) -> Obj { let mut o = base.clone(); for (k, v) in more.as_object().unwrap() { o.insert(k.clone(), v.clone()); } o }
fn entry(t: &Obj) -> Entry { entry_of(t, "", sw::clock::now()) }

#[test]
fn herdrs_sidebar_every_stage_the_entrys_three_rows_are_the_board_rows_number_and_title_who_and_where_it_stands_and_its_numbers_never_its_second_line() {
    let w = world();
    let id = w.add("Show automations in the main list");
    let base = with(&task(&id), json!({ "agent": "claude", "app": "claude", "link": { "pane": "w1:p1", "socket": "x" } }));
    let failed_once = json!({ "round": 1, "gate": "major", "meets": true, "pass": false, "findings": [{ "id": "F1", "severity": "critical", "where": "a.js", "what": "Broken" }] });
    let passed_once = json!({ "round": 1, "gate": "major", "meets": true, "pass": true, "findings": [] });
    // A task as the board shows it at each stage: what is saved and read, row 2 (with why it waits for you, or what
    // went wrong), row 3's numbers.
    let stages = [
        (json!({ "stage": "starting", "state": "working", "note": "Starting" }), "board · starting", "", ""),
        (json!({ "stage": "setup", "state": "working", "note": "Setting up" }), "board · setting up", "", ""),
        (json!({ "stage": "working", "state": "working", "note": "Reading the list code", "progress": 8, "eta": 16 }), "agent · working", "Reading the list code", "8% 16m"),
        (json!({ "stage": "working", "state": "working", "note": "Just started", "plain": true, "progress": 0 }), "agent · working", "", "0%"),
        (json!({ "stage": "working", "state": "blocked", "kind": "permission", "note": "Queued: open the agent and answer its dialog first" }), "asks for your OK · Queued: open the agent and answer its dialog first", "", ""),
        (json!({ "stage": "checking", "state": "working", "note": "Running the check · 12 of 40", "progress": 30, "eta": 2 }), "board · checking", "Running the check · 12 of 40", "30% 2m"),
        (json!({ "stage": "pushing", "state": "working", "note": "Pushing the branch" }), "board · pushing", "Pushing the branch", ""),
        // the agent's own entry while its work is reviewed
        (json!({ "stage": "reviewing", "state": "working", "reviewRound": 1, "note": "Reading the diff", "progress": 40, "eta": 3, "pr": "https://example.com/pull/113" }), "agent · under review · R#1 PR#113", "Reading the diff", "40% 3m"),
        (json!({ "stage": "reviewneeds", "state": "blocked", "reviewRound": 1, "note": "The reviewer needs you" }), "needs you · The reviewer needs you · R#1", "", ""),
        (json!({ "stage": "asks", "state": "blocked", "kind": "question", "note": "Sand or pebbles?" }), "asks you · Sand or pebbles?", "", ""),
        (json!({ "stage": "asks", "state": "blocked", "kind": "permission", "note": "Need your OK to delete the test data" }), "asks for your OK · Need your OK to delete the test data", "", ""),
        (json!({ "stage": "asks", "state": "blocked", "kind": "auth", "note": "Need a GitHub login to open the PR" }), "needs a login · Need a GitHub login to open the PR", "", ""),
        // no words of its own: the row says "Needs a login" again, the entry does not
        (json!({ "stage": "failed", "state": "blocked", "kind": "auth", "failure": { "auth": true, "title": "Not signed in" } }), "needs a login · Not signed in", "", ""),
        (json!({ "stage": "failed", "state": "error", "failure": { "title": "Check failed" }, "note": "Check failed" }), "went wrong · Check failed", "", ""),
        (json!({ "stage": "nosummary", "state": "error", "note": "Stopped without a summary" }), "needs you · Stopped without a summary", "", ""),
        (json!({ "stage": "approval", "state": "blocked", "kind": "permission", "reviewRound": 1, "review": failed_once, "reviews": [failed_once], "pr": "https://example.com/pull/113" }), "review failed · 1 critical · R#1 PR#113", "", ""),
        (json!({ "stage": "approval", "state": "blocked", "kind": "permission", "reviewRound": 1, "review": passed_once, "reviews": [passed_once], "pr": "https://example.com/pull/113" }), "ready to approve · R#1 PR#113", "Pass", ""),
        (json!({ "stage": "approval", "state": "blocked", "kind": "permission", "syncBlocked": { "why": "main moved and the merge conflicts" }, "note": "main moved and the merge conflicts" }), "behind main · main moved and the merge conflicts", "", ""),
        (json!({ "stage": "approval", "state": "blocked", "kind": "permission", "mergeFailed": true, "failure": { "title": "The merge failed" }, "note": "The merge failed" }), "went wrong · The merge failed", "", ""),
        (json!({ "stage": "merging", "state": "working", "note": "Merging" }), "board · merging", "", ""),
        (json!({ "stage": "stopped", "state": "idle", "note": "Stopped" }), "to do", "Stopped", ""),
        (json!({ "stage": "done", "state": "done", "note": "Merged into main." }), "done", "", ""),
    ];
    let theme = Theme::default_dark(true);
    let mut s = State::new(Default::default(), Default::default());
    s.data.keys = sw::store::keys::repo_keys();
    for (patch, stands, line, numbers) in &stages {
        let t = with(&base, patch.clone());
        let (e, r) = (entry(&t), as_row(&t));
        let name = format!("{} {} {}", patch.s("stage"), patch.s("state"), patch.s("kind"));
        assert_eq!((e.name.as_str(), e.stands.as_str(), e.line.as_str(), e.progress.as_str()), ("PRJ-1 Show automations in the main list", *stands, "", *numbers), "{name}");
        assert!(!format!("{e:?}").contains("left"), "{name}: never \"left\": {e:?}");
        // The row says what the agent does; the entry does not, nor any word of it.
        if !line.is_empty() { assert!(plain_words(&sentence(&r).text()).starts_with(*line), "{name}"); assert!(!e.stands.contains(*line) && !e.progress.contains(*line), "{name}"); }
        // Word for word what the board draws: its percent, its minutes left without the word, its tags.
        let f = row_fields(&r, sw::clock::now());
        assert_eq!(e.progress, [plain_words(&f.percent.text()), plain_words(&f.eta.text()).trim_end_matches(" left").to_string()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" "), "{name}");
        assert!(e.stands.ends_with(&[plain_words(&f.review.text()), plain_words(&f.pr.text())].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")), "{name}");
        let one = std::sync::Arc::new(r.clone());
        let lay = row_layout(&mut s, &theme, std::slice::from_ref(&one), 200, &[vec![one.clone()]], 200);
        assert!(plain_words(&row(&s, &theme, &r, 200, &lay).text()).contains(&e.name) || r.s("state") == "done", "{name}");
    }
    // The reviewer's own entry names the task the same way, with the reviewer as who, whatever the task waits for.
    let in_review = with(&base, json!({ "stage": "reviewing", "state": "working", "reviewRound": 2, "note": "Reading the diff", "progress": 40 }));
    let rv = reviewer_entry(&in_review, sw::clock::now());
    assert_eq!((rv.name.as_str(), rv.stands.as_str(), rv.line.as_str(), rv.progress.as_str()), (entry(&in_review).name.as_str(), "reviewer · under review · R#2", "", "40%"));
    // The two live agents of a task under review are told apart: each entry names the agent it stands for.
    assert_eq!(entry(&in_review).stands, "agent · under review · R#2"); assert_ne!(entry(&in_review).stands, rv.stands);
    // The row's time is the entry's too, by the minute: "10m" at work as the row has it, "ago" where the row says so.
    let now = sw::clock::now();
    let at = now - 10 * 60000;
    let old = with(&base, json!({ "stage": "working", "state": "working", "at": at, "since": at }));
    assert_eq!(entry(&old).age, plain_words(&row_fields(&as_row(&old), now).elapsed)); assert_eq!(entry(&old).age, "10m");
    assert_eq!(entry(&with(&base, json!({ "stage": "asks", "state": "blocked", "kind": "question", "at": at }))).age, "10m ago");
    assert_eq!(entry(&with(&base, json!({ "stage": "working", "state": "working", "at": now - 5000, "since": now - 5000 }))).age, "<1m");
    assert_eq!(reviewer_entry(&with(&base, json!({ "stage": "reviewneeds", "state": "blocked", "reviewRound": 1 })), now).place, "reviewer · needs you");
    // A research task and an automation's task carry their tags; a repo's key is the number, as on the row.
    assert_eq!(entry(&with(&base, json!({ "stage": "working", "state": "working", "research": true, "automation": { "id": "a1" } }))).stands, "agent · working · [research] [auto]");
    sw::store::settings::change::set_value("repo.key", &json!("HSW"), &Scope::repo("proj")).unwrap();
    assert_eq!(task_name(&base), "HSW-1 Show automations in the main list");
    // herdr keeps 80 characters: a longer name is cut here, with the mark that says so, and the number is never what is cut.
    let long = entry(&with(&base, json!({ "title": "T".repeat(100), "stage": "asks", "state": "blocked", "kind": "question", "note": "word ".repeat(40) })));
    assert_eq!(long.line, ""); assert_eq!(long.name.chars().count(), CAP); assert!(long.name.ends_with('…')); assert!(long.name.starts_with("HSW-1 T"));
    // Hours to go are bare too.
    assert_eq!(entry(&with(&base, json!({ "stage": "working", "state": "working", "progress": 1, "eta": 1200 }))).progress, "1% 20h");
    // Waiting for a free slot: its place in the queue, and nothing of the row's sentence.
    let queued = entry(&with(&base, json!({ "stage": "queued", "state": "working", "queuePlace": 2, "note": "Waiting for a free slot" })));
    assert_eq!((queued.line.as_str(), queued.progress.as_str()), ("", "Q#2"));
    // The Coordinator, no task: its name, where it stands in the words of the line above the board's box, its last message.
    // (The Rust entry takes the state's words as the Coordinator's sidebar has them: coordinator_stands.)
    let stands = |state: &str| sw::status_words::coordinator_stands(state, "");
    let c = coordinator_entry(&stands("idle"), 0, "Done.\nBoth tasks are added.");
    assert_eq!(c, Entry { name: "Coordinator".into(), place: "Coordinator · idle".into(), stands: "Coordinator · idle".into(), age: String::new(), line: "Done. Both tasks are added.".into(), progress: String::new(), activity: String::new(), since: 0, waiting: String::new(), label: String::new() });
    assert_eq!(coordinator_entry(&stands("working"), 2, "").stands, "Coordinator · working · 2 messages wait to be sent");
    assert_eq!(coordinator_entry(&stands("blocked"), 0, "").stands, "Coordinator · asks you");
}

fn entry_at(t: &Obj, now: i64) -> Entry { entry_of(t, "", now) }

#[test]
fn every_kind_of_work_without_the_agent_has_its_activity_and_since_when_and_row_2_its_detail() {
    let w = world();
    let id = w.add("Show the stage");
    let now = sw::clock::now();
    let (min, t0) = (60000, now - 3 * 60000);
    let base = with(&task(&id), json!({ "agent": "claude", "app": "claude", "at": t0, "since": t0, "link": { "pane": "w1:p1", "socket": "x", "reviewer": { "pane": "w1:p2" } } }));
    let cases = [
        // (task as the board shows it, activity, since, row 2)
        (json!({ "stage": "working", "state": "working", "note": "Reading" }), "", 0, "agent · working"),
        (json!({ "stage": "setup", "state": "working" }), "setup", t0, "board · setting up"),
        (json!({ "stage": "checking", "state": "working", "check": { "at": t0, "runAt": t0, "usual": 5 * min, "state": "running", "done": 31, "total": 47, "unit": "tests" } }), "tests", t0, "board · checking · 31/47 tests · 3m/5m"),
        (json!({ "stage": "checking", "state": "working", "check": { "at": t0, "runAt": t0, "usual": 0 } }), "check", t0, "board · checking · 3m"),
        (json!({ "stage": "checking", "state": "working", "check": { "at": t0, "state": "waiting", "ahead": 2 } }), "check", t0, "board · checking · waiting for its turn · 2 ahead"),
        (json!({ "stage": "reviewing", "state": "working", "reviewRound": 2, "reviewAt": t0 + min }), "review", t0 + min, "agent · under review · R#2"),
        (json!({ "stage": "reviewing", "state": "working", "reviewRound": 1, "reviewAt": t0, "link": { "pane": "w1:p1", "socket": "x", "reviewer": { "pane": "w1:p2", "qa": true } } }), "qa", t0, "agent · QA · R#1"),
        (json!({ "stage": "merging", "state": "working", "autoMerge": true, "checksWait": { "since": t0, "names": ["build", "test"], "flows": ["CI"] }, "pr": "https://example.com/pull/9" }), "ci", t0, "board · waiting for GitHub CI · build, test, CI · PR#9"),
        (json!({ "stage": "merging", "state": "working", "lineAt": t0, "note": "Waiting to merge: proj/2 goes first" }), "merge", t0, "board · waiting to merge · proj/2 goes first"),
        (json!({ "stage": "merging", "state": "working" }), "merge", t0, "board · merging"),
        (json!({ "stage": "pushing", "state": "working" }), "merge", t0, "board · pushing"),
        // waiting for a free slot: nothing runs yet
        (json!({ "stage": "queued", "state": "working", "queuePlace": 1 }), "", 0, "queued"),
        // herdr sees the agent's own dialog: the row's plain "Needs you" is not said twice
        (json!({ "stage": "working", "state": "blocked", "note": "Needs you", "plain": true }), "", 0, "needs you"),
        // waits for you: no activity, and why
        (json!({ "stage": "asks", "state": "blocked", "kind": "question", "note": "Sand or pebbles?" }), "", 0, "asks you · Sand or pebbles?"),
        (json!({ "stage": "failed", "state": "error", "failure": { "title": "The check failed: 2 tests" } }), "", 0, "went wrong · The check failed: 2 tests"),
        (json!({ "stage": "approval", "state": "blocked", "kind": "permission" }), "", 0, "ready to approve"),
    ];
    for (patch, activity, since, stands) in cases {
        let t = with(&base, patch.clone());
        let e = entry_at(&t, now);
        assert_eq!((e.activity.as_str(), e.since, e.stands.as_str()), (activity, since, stands), "{patch}");
    }
    // The reviewer's own pane has its agent at work, which herdr shows itself: no activity there.
    let rv = reviewer_entry(&with(&base, json!({ "stage": "reviewing", "state": "working", "reviewRound": 1, "reviewAt": t0 })), now);
    assert_eq!((rv.activity.as_str(), rv.stands.as_str()), ("", "reviewer · under review · R#1"));
}

#[test]
fn a_merge_waiting_for_github_checks_writes_activity_ci_on_the_tasks_pane_and_takes_it_off_once_merged() {
    let w = pr_world(json!({}));
    let id = to_approval(&w, "Waits for GitHub");
    let head = task(&id).t("prHead");
    let listed = [json!({ "__typename": "CheckRun", "name": "build", "status": "IN_PROGRESS", "conclusion": "", "workflowName": "CI" })];
    w.gh_says(json!({ "view": { "state": "OPEN", "headRefOid": head, "statusCheckRollup": listed, "comments": [], "reviews": [], "author": { "login": "me" } } }));
    finish_line::approve(&id, None, false).unwrap();
    let t = settle(&id);
    assert_eq!(t.s("stage"), "merging", "{}", t.at("failure"));
    let said = |w: &World| -> Vec<String> { w.state().arr("metadata").iter().filter(|m| m.s("pane") == t.at("link").s("pane")).map(|m| m.arr("args").iter().map(text).collect::<Vec<_>>().join(" ")).collect() };
    let last = said(&w).last().cloned().unwrap_or_default();
    let since = t.at("checksWait").i("since");
    assert!(last.contains("--display-agent board · waiting for GitHub CI · build") && last.contains("--token activity=ci") && last.contains(&format!("--token activity_since={since}")), "{last}");
}

// Who a task waits for: the `waiting` token on its pane (flow/sidebar_waits.rs). `jean` for a real question or decision
// of the human's, `coordinator` for what a coordinator may settle, `board` while something runs without the agent, none
// otherwise; a conversation's stop is yours, whatever its last line says (PRJ-115).
fn waiting(t: &Obj) -> String { entry_of(t, "", sw::clock::now()).waiting }
fn waiting_base(w: &World) -> Obj {
    let id = w.add("Say who it waits for");
    with(&task(&id), json!({ "agent": "claude", "app": "claude", "link": { "pane": "w1:p1", "socket": "x" } }))
}
fn failed_review() -> Value { json!({ "round": 1, "gate": "major", "meets": true, "pass": false, "findings": [{ "id": "F1", "severity": "critical", "where": "a.js", "what": "Broken" }] }) }
/// Its agent's own `blocked` report, as `report --state blocked` keeps it.
fn reported(kind: &str, motif: Value, msg: &str) -> Value {
    json!({ "stage": "asks", "state": "blocked", "kind": kind, "msg": msg, "note": msg, "blocked": { "at": 5, "n": 1, "kind": kind, "motif": motif, "msg": msg } })
}

#[test]
fn every_wait_says_whether_it_is_jeans_the_coordinators_the_boards_or_nobodys() {
    let w = world();
    let b = waiting_base(&w);
    let fr = failed_review();
    let cases = [
        // its agent's own report: a real question or decision of yours
        (reported("question", json!("client"), "Sand or pebbles?"), "jean"),
        (reported("permission", json!("irreversible"), "Migration de base : accord de Jean requis"), "jean"),
        (reported("auth", json!("acces"), "Need a GitHub login to open the PR"), "jean"),
        // the board's own stops that only you lift
        (json!({ "stage": "plan", "state": "blocked", "kind": "permission" }), "jean"),
        (json!({ "stage": "pick", "state": "blocked", "kind": "permission" }), "jean"),
        (json!({ "stage": "failed", "state": "blocked", "kind": "auth", "failure": { "auth": true, "title": "Not signed in" } }), "jean"),
        (json!({ "stage": "stopped", "state": "blocked", "limitStop": { "what": "tokens" }, "blocked": { "motif": "limite-budget", "msg": "Reached its tokens" } }), "jean"),
        (json!({ "stage": "reviewneeds", "state": "blocked", "note": "The reviewer needs you" }), "jean"),
        // without approve.coordinator yes, a merge's yes and the review limit are yours
        (json!({ "stage": "approval", "state": "blocked", "kind": "permission", "risk": { "class": "risqué" } }), "jean"),
        (json!({ "stage": "approval", "state": "blocked", "kind": "permission", "reviewRound": 1, "review": fr, "reviews": [fr] }), "jean"),
        (json!({ "stage": "asks", "state": "blocked", "kind": "question", "msg": "Review rounds used up", "blocked": { "motif": "limite-revue", "msg": "Review rounds used up" } }), "jean"),
        // what a coordinator settles whatever that setting says
        (json!({ "stage": "failed", "state": "error", "failure": { "title": "The check failed: 2 tests" } }), "coordinator"),
        (json!({ "stage": "nosummary", "state": "error", "note": "Stopped without a summary" }), "coordinator"),
        (json!({ "stage": "asks", "state": "blocked", "kind": "question", "msg": "Dropped: nothing to do", "dropped": { "at": 5, "msg": "nothing to do" }, "blocked": { "at": 5, "n": 1, "kind": "question", "msg": "Dropped: nothing to do" } }), "coordinator"),
        (json!({ "stage": "asks", "state": "blocked", "kind": "question", "msg": "A conflict with main waits for you", "failure": { "title": "Conflict with main" } }), "coordinator"),
        // the board is on it: what `activity` says
        (json!({ "stage": "checking", "state": "working" }), "board"),
        (json!({ "stage": "reviewing", "state": "working", "reviewRound": 1 }), "board"),
        (json!({ "stage": "merging", "state": "working" }), "board"),
        // a conversation's stop is yours, whatever its last line says (PRJ-115)
        (json!({ "stage": "asks", "state": "blocked", "kind": "question", "chatOnly": true, "msg": "Le tableau est à jour.", "note": "Le tableau est à jour." }), "jean"),
        // nobody: at work, waiting on others, archived
        (json!({ "stage": "working", "state": "working", "note": "Reading" }), ""),
        (json!({ "stage": "asks", "state": "blocked", "kind": "other", "msg": "Waits for the client", "blocked": { "at": 5, "kind": "other", "msg": "Waits for the client" } }), ""),
        (json!({ "stage": "asks", "state": "blocked", "kind": "question", "msg": "Sand?", "archivedAt": 9 }), ""),
    ];
    for (patch, who) in cases { assert_eq!(waiting(&with(&b, patch.clone())), who, "{patch}"); }
}

#[test]
fn a_conversation_waits_for_jean_at_every_stop_whatever_its_last_line_says() {
    let w = world();
    let b = waiting_base(&w);
    let chat = |msg: &str| json!({ "stage": "asks", "state": "blocked", "kind": "question", "chatOnly": true, "msg": msg, "note": msg });
    assert_eq!(waiting(&with(&b, chat("On garde le sable ou les galets ?"))), "jean");
    assert_eq!(waiting(&with(&b, chat("J'ai fini la relecture, rien à signaler."))), "jean");
    // Its agent asked once, you answered in its terminal, and its turn ended with information: still a stop of yours.
    let mut t = with(&b, reported("question", json!("client"), "Sand or pebbles?"));
    t.put("chatOnly", true);
    t.put("msg", "Done: sand it is.");
    assert_eq!(waiting(&t), "jean");
}

#[test]
fn under_approve_coordinator_yes_an_approval_a_failed_review_and_the_review_limit_wait_for_the_coordinator() {
    let w = world();
    cli(&["set", "approve.coordinator", "yes"]).unwrap();
    let b = waiting_base(&w);
    let fr = failed_review();
    // TLS-85 and PRJ-93: a failed review waiting at approval, a risky merge, the review limit.
    for patch in [
        json!({ "stage": "approval", "state": "blocked", "kind": "permission", "reviewRound": 1, "review": fr, "reviews": [fr] }),
        json!({ "stage": "approval", "state": "blocked", "kind": "permission", "risk": { "class": "risqué" } }),
        json!({ "stage": "asks", "state": "blocked", "kind": "question", "msg": "Review rounds used up", "blocked": { "motif": "limite-revue", "msg": "Review rounds used up" } }),
    ] { assert_eq!(waiting(&with(&b, patch.clone())), "coordinator", "{patch}"); }
    // Its agent's own question stays yours, and so does the token limit.
    assert_eq!(waiting(&with(&b, reported("question", json!("client"), "Sand or pebbles?"))), "jean");
    assert_eq!(waiting(&with(&b, json!({ "stage": "stopped", "state": "blocked", "limitStop": { "what": "tokens" }, "blocked": { "motif": "limite-budget", "msg": "Reached its tokens" } }))), "jean");
}

#[test]
fn the_reviewers_pane_and_the_coordinators_have_no_waiting_and_a_tasks_pane_gets_the_token_or_has_it_cleared() {
    let w = world();
    let b = waiting_base(&w);
    let asks = with(&b, reported("question", json!("client"), "Sand or pebbles?"));
    assert_eq!(reviewer_entry(&asks, sw::clock::now()).waiting, "");
    assert_eq!(coordinator_entry("idle", 0, "").waiting, "");
    let args = |e: &sw::flow::sidebar_entry::Entry| sw::flow::sidebar::pane_args(e, "").join(" ");
    let e = entry_of(&asks, "", sw::clock::now());
    assert!(args(&e).ends_with("--clear-token activity --clear-token activity_since --token waiting=jean"), "{}", args(&e));
    let e = entry_of(&with(&b, json!({ "stage": "working", "state": "working" })), "", sw::clock::now());
    assert!(args(&e).ends_with("--clear-token waiting"), "{}", args(&e));
}
