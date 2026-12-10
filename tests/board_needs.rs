//! A task that waits for you says what it needs: its mark (? an answer, ! a yes or no, @ a sign-in) and the words beside
//! it, on a row, in the task panel and on the web board; never the look of one that went wrong. A task a limit stopped,
//! or near its limit, says so too.
mod question;

use serde_json::{json, Value};
use sw::board::state::State;
use sw::board::theme::Theme;
use sw::json::*;
use sw::shown::states::standing;

/// What else the system banner says (health checks, two machines) and a terminal gone, with its two ways on.
mod banner;

fn base() -> Value { json!({ "id": "proj/1", "title": "Plan v1", "agent": "claude", "app": "claude", "at": sw::clock::now(), "owner": "me" }) }
fn with(more: Value) -> Obj { let mut b = base(); for (k, v) in more.as_object().unwrap() { b[k] = v.clone(); } obj(b) }
fn asks(kind: Option<&str>) -> Obj { let mut o = with(json!({ "state": "blocked", "stage": "asks", "msg": "What one job must v1 nail?" })); if let Some(k) = kind { o.put("kind", k); } o }
fn login() -> Obj { with(json!({ "state": "blocked", "kind": "auth", "stage": "failed", "msg": "", "failure": { "auth": true, "title": "Needs a login", "detail": "Not logged in", "next": "Sign in to the agent." } })) }
fn broke() -> Obj { with(json!({ "state": "error", "stage": "nosummary", "msg": "Stopped without a summary" })) }
fn row(r: &Obj, width: usize) -> String {
    let t = Theme::default_dark(true);
    let mut s = State::new(Default::default(), Default::default());
    let rec = std::sync::Arc::new(r.clone());
    let lay = sw::board::view::row::row_layout(&mut s, &t, std::slice::from_ref(&rec), width, &[vec![rec.clone()]], 200);
    sw::board::view::row::row_lines(&s, &t, r, width, &lay).iter().map(|l| l.text()).collect::<Vec<_>>().join("\n")
}
fn page(r: &Obj, width: usize, full: bool) -> String { let mut s = State::new(Default::default(), Default::default()); sw::board::view::panel::panel(&mut s, &Theme::default_dark(true), r, width, full, 0).iter().map(|l| l.text()).collect::<Vec<_>>().join("\n") }
fn has(text: &str, re: &str) -> bool { regex::Regex::new(re).unwrap().is_match(text) }

#[test]
fn a_blocked_tasks_mark_says_what_it_needs_and_is_never_the_mark_of_one_that_went_wrong() {
    for width in [40, 80, 160] {
        assert!(has(&row(&asks(Some("question")), width), r"^ \? #\d+ +Plan v1 "), "a question at {width}");
        assert!(has(&row(&asks(Some("permission")), width), r"^ ! #\d+ +Plan v1 "));
        assert!(has(&row(&asks(Some("auth")), width), r"^ @ #\d+ +Plan v1 "));
        assert!(has(&row(&login(), width), r"^ @ #\d+ +Plan v1 "), "a login that failed at {width}");
        assert!(has(&row(&asks(None), width), r"^ ! #\d+ +Plan v1 "));
        assert!(has(&row(&broke(), width), r"^ ✗ #\d+ +Plan v1 "));
    }
    let ready = with(json!({ "state": "blocked", "kind": "permission", "stage": "approval", "msg": "Approve to merge?" }));
    for width in [40, 160] { assert!(has(&row(&ready, width), r"^ ◆ #\d+ +Plan v1 "), "a merge to approve at {width}"); }
    let t = Theme::default_dark(false);
    assert_eq!(sw::board::view::fields::mark(&t, &ready).0[0].c, sw::shown::ink::Ink::Green);
    assert_eq!(sw::board::view::fields::mark(&t, &asks(Some("permission"))).0[0].c, sw::shown::ink::Ink::Red);
    let marks: Vec<String> = [asks(Some("question")), asks(Some("permission")), asks(Some("auth")), asks(None)].iter().map(|r| sw::board::view::fields::mark(&t, r).text()).collect();
    assert_eq!(marks, vec!["?", "!", "@", "!"]);
}

#[test]
fn the_words_beside_the_mark_agree_with_the_kind() {
    assert!(has(&page(&asks(Some("question")), 80, false), r"\n State        \? asks you · 0s ago\n") && has(&page(&asks(Some("question")), 80, false), r"\n Asks you ─+\n What one job must v1 nail\?"), "{}", page(&asks(Some("question")), 80, false));
    assert!(has(&page(&asks(Some("permission")), 80, false), r"\n State        ! asks for your OK · 0s ago\n") && has(&page(&asks(Some("permission")), 80, false), r"\n Asks for your OK ─+\n"));
    assert!(has(&page(&asks(Some("auth")), 80, false), r"\n State        @ needs a login · 0s ago\n") && has(&page(&asks(Some("auth")), 80, false), r"\n Needs a login ─+\n"));
    assert!(has(&page(&asks(None), 80, false), r"\n State        ! needs you · 0s ago\n") && has(&page(&asks(None), 80, false), r"\n Needs you ─+\n"));
    assert!(has(&page(&login(), 80, false), r"\n State        @ needs a login · 0s ago\n") && !page(&login(), 80, false).contains("Went wrong"));
    assert!(has(&page(&broke(), 80, false), r"\n State        ✗ needs you · 0s ago\n"));
    let mut failed = asks(Some("question")); failed.put("failure", json!({ "title": "Merge conflict with main" }));
    assert_eq!(standing(&failed), "needs you");
    assert_eq!(standing(&with(json!({ "state": "blocked", "kind": "permission", "stage": "approval" }))), "ready to approve");
    assert_eq!(standing(&with(json!({ "state": "working", "stage": "working" }))), "working");
}

#[test]
fn the_kind_comes_from_where_the_task_stands_and_the_terminals_records_carry_it() {
    let kind = |t: Value, live: Value| { let s = sw::state::show(&with(t), &live, sw::clock::now()); (s.state, s.kind) };
    assert_eq!(kind(json!({ "stage": "asks" }), Value::Null), ("blocked", Some("question".into())));
    assert_eq!(kind(json!({ "stage": "asks", "kind": "auth" }), Value::Null), ("blocked", Some("auth".into())));
    assert_eq!(kind(json!({ "stage": "approval" }), Value::Null), ("blocked", Some("permission".into())));
    assert_eq!(kind(json!({ "stage": "failed", "failure": { "auth": true } }), Value::Null), ("blocked", Some("auth".into())));
    assert_eq!(kind(json!({ "stage": "failed", "failure": {} }), Value::Null), ("error", None));
    assert_eq!(kind(json!({ "stage": "working" }), json!({ "status": "blocked" })), ("blocked", None));
    let web = Theme::web();
    let at = |r: &Obj| sw::board::view::fields::mark(&web, r);
    assert_eq!([asks(Some("question")), asks(Some("permission")), asks(Some("auth")), asks(None), broke()].iter().map(|r| at(r).text()).collect::<Vec<_>>(), vec!["?", "!", "@", "!", "✗"]);
    assert!([asks(Some("question")), asks(Some("auth")), broke()].iter().all(|r| at(r).0[0].c == sw::shown::ink::Ink::Red));
    assert!(sw::board::update::beat::osc(&asks(Some("question"))).starts_with("\x1b]7501;state=blocked:id=proj/1:kind=question:"));
    assert!(!sw::board::update::beat::osc(&broke()).contains("kind="));
}

#[test]
fn a_task_a_limit_stopped_and_one_near_its_limit_say_so() {
    let stopped = |ls: Value, msg: &str| { let mut r = with(json!({ "stage": "stopped", "state": "blocked", "msg": msg, "raw": msg, "limitStop": ls, "link": { "pane": "p1" } })); r.put("kind", Value::Null); r };
    let time = stopped(json!({ "what": "time", "limit": "2h", "role": "agent", "used": 8400000, "at": 1 }), "stopped at its 2h limit");
    assert_eq!(standing(&time), "needs you");
    let p = page(&time, 110, true);
    assert!(has(&p, r"\n Stopped at a limit ─+\n It stopped at its 2h limit, after 2h20m\. Its work is kept as it is and nothing was merged\.\n"), "{p}");
    assert!(p.contains("herdr-projects set limit.time <value> --task proj/1"));
    let flat = |r: &Obj| regex::Regex::new(r"\s+").unwrap().replace_all(&page(r, 110, true), " ").into_owned();
    assert!(has(&flat(&time), r"carries on, and so does a reply to the agent\. \S+ takes the work as it is, through the check and the review\."), "{}", flat(&time));
    assert!(has(&flat(&stopped(json!({ "what": "time", "limit": "30m", "role": "reviewer", "used": 1860000, "at": 1 }), "stopped at its 30m limit")), r"The reviewer stopped at its 30m limit, after 31m\.[\s\S]*carries on: it is reviewed again"));
    assert!(has(&flat(&stopped(json!({ "what": "tokens", "limit": "350k", "role": "reviewer", "review": true, "used": 360000, "at": 1 }), "stopped at 350k tokens")), r"It stopped at 350k tokens, with 360k tokens used\.[\s\S]*carries on: the review goes to the agent"));
    assert!(has(&flat(&stopped(json!({ "what": "tokens", "limit": "5m", "role": "reviewer", "ready": true, "used": 5200000, "at": 1 }), "stopped at 5m tokens")), r"It stopped at 5m tokens, with 5\.2m tokens used\.[\s\S]*carries on: its work was finished and reviewed, and is put up for approval"));
    let near = with(json!({ "state": "working", "stage": "working", "msg": "Running the tests", "limits": { "time": { "limit": "2h", "used": 6000000 }, "tokens": { "limit": "500k", "used": 410000, "kind": "claude" }, "near": "1h40m of its 2h · 410k of 500k tokens" } }));
    assert!(has(&page(&near, 110, true), r"\n Time         1h40m of 2h, this run\n Tokens       410k of 500k\n"), "{}", page(&near, 110, true));
    assert_eq!(sw::shown::row_says::sentence(&near).text(), "1h40m of its 2h · 410k of 500k tokens · Running the tests");
    let uncounted = with(json!({ "state": "working", "stage": "working", "msg": "Running the tests", "limits": { "tokens": { "limit": "500k", "used": 0, "kind": "a-program-with-no-counter" } } }));
    assert!(page(&uncounted, 110, true).contains("\n Tokens       not counted for this program · limit 500k\n"));
}

#[test]
fn a_task_that_needs_you_says_which_queued_tasks_it_holds_up_on_its_row_in_its_panel_and_on_the_web() {
    let waits = |id: &str, title: &str, left: Value| obj(json!({ "id": id, "title": title, "stage": "after", "state": "working", "afterLeft": left, "at": sw::clock::now() }));
    let mut s = State::new(Default::default(), Default::default());
    s.data.items = [asks(Some("question")), waits("proj/2", "Next", json!(["proj/1"])), waits("proj/3", "Other", json!(["proj/9"])), waits("proj/4", "Then", json!(["proj/1", "proj/9"]))].into_iter().map(std::sync::Arc::new).collect();
    // another machine's: one queued after a task of its own, one after a task of this machine (by its own label for it)
    let far = |id: &str, left: Value| { let mut r = waits(id, "Far", left); r.put("id", format!("vm:{id}")); r.put("rid", id); r.put("host", "vm"); r.put("key", "VM"); std::sync::Arc::new(r) };
    let mut theirs = asks(Some("question")); theirs.put("id", "vm:x/1"); theirs.put("rid", "x/1"); theirs.put("host", "vm");
    // what vm calls the machines of its list: `mac` is this one, `build-box` the one this board calls vm-c (the same
    // host), `vm-z` one this board does not know
    let entry = |label: &str, target: &str| sw::remote::sidebar::Entry { label: label.into(), target: target.into(), enabled: true, ..Default::default() };
    let list = vec![entry("mac", &format!("me@{}", sw::remote::check::hostname())), entry("build-box", "me@c.example"), entry("vm-z", "me@z.example")];
    let machine = |label: &str, target: &str| sw::remote::Machine { id: String::new(), target: target.into(), session: String::new(), label: label.into() };
    s.remotes.insert("vm".into(), sw::board::data::Remote { machine: machine("vm", "me@vm.example"), sidebar: Some(list), items: vec![std::sync::Arc::new(theirs), far("x/5", json!(["x/1"])), far("x/6", json!(["mac:proj/1"])), far("x/7", json!(["vm-z:proj/1"])), far("x/8", json!(["build-box:c/1"]))], ..Default::default() });
    let mut cs = asks(Some("question")); cs.put("id", "vm-c:c/1"); cs.put("rid", "c/1"); cs.put("host", "vm-c");
    s.remotes.insert("vm-c".into(), sw::board::data::Remote { machine: machine("vm-c", "me@c.example"), items: vec![std::sync::Arc::new(cs), far("c/9", json!([]))], ..Default::default() });
    sw::board::update::list::relist(&mut s);
    let mine = s.data.items[0].clone();
    assert_eq!(mine.at("holdsUp"), &json!(["#2", "#4", "vm:VM-6"]));
    assert_eq!(s.remotes["vm"].items[0].at("holdsUp"), &json!(["vm:VM-5"]));
    assert_eq!(s.remotes["vm-c"].items[0].at("holdsUp"), &json!(["vm:VM-8"]), "a machine vm knows by another name");
    assert!(!s.data.items[1].has("holdsUp"), "a task held up by none says nothing");
    // first on its line, so a long question never cuts it off
    let said = sw::shown::row_says::sentence(&mine).text();
    assert_eq!(said, "Holds up #2, #4, vm:VM-6 · What one job must v1 nail?");
    assert!(row(&mine, 80).contains("Holds up #2, #4, vm:VM-6"), "{}", row(&mine, 80));
    assert!(has(&page(&mine, 80, false), r"\n Holds up     #2, #4, vm:VM-6\n"), "{}", page(&mine, 80, false));
    let web = sw::webui::model::list::row_of(&s, &Theme::web(), &mine, sw::clock::now());
    assert!(web.to_string().contains("Holds up #2, #4, vm:VM-6"), "{web}");
    // finished work that waits for your yes holds them up too
    let mut ready = (*mine).clone(); ready.put("kind", "permission"); ready.put("stage", "approval"); ready.put("msg", "");
    assert!(sw::shown::row_says::sentence(&ready).text().starts_with("Holds up #2, #4, vm:VM-6"));
    // once it is under way again, nothing is said
    let mut going = (*mine).clone(); going.put("state", "working"); going.put("stage", "working");
    assert!(!sw::shown::row_says::sentence(&going).text().contains("Holds up") && !page(&going, 80, false).contains("Holds up"));
    // the wait over: none left
    s.data.items[1] = std::sync::Arc::new(waits("proj/2", "Next", json!([])));
    sw::board::update::list::relist(&mut s);
    assert_eq!(s.data.items[0].at("holdsUp"), &json!(["#4", "vm:VM-6"]));
}

#[test]
fn another_machines_names_for_machines_are_read_by_where_they_connect_and_a_shared_name_or_address_says_nothing() {
    use sw::remote::sidebar::{far_labels, Entry, Here};
    let entry = |label: &str, target: &str, addresses: &[&str]| Entry { label: label.into(), target: target.into(), enabled: true, addresses: addresses.iter().map(|a| a.to_string()).collect(), ..Default::default() };
    let machine = |label: &str, target: &str| sw::remote::Machine { id: String::new(), target: target.into(), session: String::new(), label: label.into() };
    let here = Here { names: vec!["mac-mini".into(), "192.168.1.20".into()], session: String::new() };
    let ours = [machine("vm", "me@vm.example"), machine("vm-c", "me@c.example")];
    // an entry that connects to a machine of this board is that one, even with an address this machine has too
    assert_eq!(far_labels(&[entry("build-box", "me@c.example", &["192.168.1.20"]), entry("Local mac", "me@mac-mini", &[])], &ours, &here), vec![("build-box".to_string(), "vm-c".to_string()), ("local-mac".to_string(), String::new())]);
    // a name two entries have says nothing; one that connects to no machine of this board neither
    assert_eq!(far_labels(&[entry("box", "me@c.example", &[]), entry("box", "me@vm.example", &[]), entry("z", "me@z.example", &[])], &ours, &here), vec![]);
    // vm calls the machine this board calls vm-c `vm`: its list wins over the label that is also its own
    let far: sw::after::holds::Far = [("vm".to_string(), far_labels(&[entry("vm", "me@c.example", &[])], &ours, &here))].into_iter().collect();
    let r = |id: &str, host: &str| obj(json!({ "id": format!("{host}:{id}"), "rid": id, "host": host }));
    let w = obj(json!({ "id": "vm:p/2", "rid": "p/2", "host": "vm", "stage": "after", "afterLeft": ["vm:p/1"] }));
    assert_eq!((sw::after::holds::waits_for(&w, &r("p/1", "vm-c"), &far), sw::after::holds::waits_for(&w, &r("p/1", "vm"), &far)), (true, false));
    assert!(!sw::after::holds::waits_for(&w, &obj(json!({ "id": "p/1" })), &far), "never this machine's task of the same id");
    // a name of its own label that its list does not tie to a machine here (unknown, or twice) is of no task here, its own neither
    for list in [vec![entry("vm", "me@z.example", &[])], vec![entry("vm", "me@c.example", &[]), entry("vm", "me@z.example", &[])], vec![]] {
        let far: sw::after::holds::Far = [("vm".to_string(), far_labels(&list, &ours, &here))].into_iter().collect();
        assert!([r("p/1", "vm"), r("p/1", "vm-c"), obj(json!({ "id": "p/1" }))].iter().all(|t| !sw::after::holds::waits_for(&w, t, &far)), "{list:?}");
    }
}
