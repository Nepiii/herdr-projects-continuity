//! With this machine the only one, there is no every machine to show: alt+m asks herdr for the machines first, says
//! when there are none, and shows every machine as soon as there is another; a board that showed every machine goes
//! back to this machine's own when the others are gone. With two machines it goes round: every machine, then each.
use crate::common;
use crate::far;
use common::board::open;
use common::*;
use sw::board::update::{update, Effect, Event};
use sw::remote::Machine;

fn machine(label: &str) -> Machine { Machine { label: label.into(), target: format!("me@{label}"), ..Default::default() } }
fn told(b: &mut common::board::Board, list: Vec<Machine>) { update(&mut b.s, Event::Machines(list)); }

#[test]
fn with_no_other_machine_alt_m_asks_for_them_and_shows_every_machine_only_once_there_is_another() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    w.add("Mine");
    let mut s = open(&w.root, 40);
    // not yet told which machines there are: herdr is asked, and the board stays on this machine's own
    let fx = s.hold("alt+m");
    assert!(fx.iter().any(|e| matches!(e, Effect::Poll(true))), "{fx:?}");
    assert_eq!((s.s.scope.as_str(), s.s.msg.as_str()), ("", "Looking for other machines…"));
    told(&mut s, vec![]);
    assert_eq!(s.s.scope, "");
    assert!(s.s.msg.starts_with("No other machines."), "{}", s.s.msg);
    // herdr has just said: pressed again, it says so at once and asks nothing
    let fx = s.hold("alt+m");
    assert!(!fx.iter().any(|e| matches!(e, Effect::Poll(_))) && s.s.msg.starts_with("No other machines.") && s.s.scope.is_empty(), "{fx:?} {}", s.s.msg);
    // a minute on, herdr is asked again: a machine was added meanwhile, so every machine shows
    sw::clock::advance(61_000);
    s.hold("alt+m");
    assert!(s.s.seeking && s.s.scope.is_empty());
    told(&mut s, vec![machine("otherbox")]);
    assert_eq!(s.s.scope, "*");
    assert!(s.text().contains("\n All machines │ "), "the filter row's first item: {}", s.text());
    // two machines: round, every machine first, then each machine by itself in herdr's sidebar order
    let mut round = vec![];
    for _ in 0..3 { s.press(&["alt+m"]); round.push(s.s.scope.clone()); }
    assert_eq!(round[2], "*"); round.truncate(2); round.sort();
    assert_eq!(round, vec!["".to_string(), "otherbox".into()]);
    // the other machine is gone: every machine is this one again, and the board shows this machine's own
    told(&mut s, vec![]);
    assert_eq!(s.s.scope, "");
    assert!(!s.text().contains("All machines │"), "{}", s.text());
}

#[test]
fn a_board_kept_on_every_machine_says_it_is_asking_and_goes_back_to_this_machine_when_there_is_no_other() {
    let w = world_with(Opts { repo: true, ..Default::default() });
    w.add("Mine");
    let mut s = open(&w.root, 60);
    s.s.scope = "*".into();
    assert!(s.text().contains("\n All machines │ "), "{}", s.text());
    told(&mut s, vec![]);
    assert_eq!(s.s.scope, "");
    assert!(!s.text().contains("All machines │"), "{}", s.text());
}

/// What the board's poll does (run/mod.rs: poll): herdr is asked which machines there are, then each one for its tasks.
fn polled(b: &mut common::board::Board) -> Vec<Effect> {
    let mut fx = update(&mut b.s, Event::Machines(sw::remote::machines()));
    for m in sw::remote::machines() { let label = m.label.clone(); let a = sw::remote::ask_list(&m, 20000); fx.extend(update(&mut b.s, Event::Remote { label, answer: a })); }
    fx
}

#[test]
fn terminal_discovery_keeps_all_machines_in_view_through_failures_and_new_answers() {
    let w = world_with(Opts { repo: true, settings: serde_json::json!({ "board.machines": "otherbox,farbox" }), ..Default::default() });
    let far = far::Far::new(&w.base);
    w.add("Mine");
    far.ends("farbox", "list", "", "sh: herdr-projects: command not found", 127);
    far.tasks("otherbox", "1.2.41", serde_json::json!([far::theirs(1)]));
    let ctx = sw::board::state::Ctx { cwd: w.root_str(), ..Default::default() };
    let mut s = common::board::Board { s: sw::board::run::start::view(ctx, &w.root), rows: 40, cols: 120, closed: false, theme: sw::board::theme::Theme::default_dark(true) };
    assert!(sw::board::update::remotes::polls(&s.s));
    let mut list = sw::remote::machines();
    list.reverse();
    told(&mut s, list.clone());
    assert_eq!(s.s.scope, "*", "neither machine has answered yet");
    assert_eq!(s.s.sel, sw::board::update::top::all_id());
    let bad = &list[0];
    update(&mut s.s, Event::Remote { label: bad.label.clone(), answer: sw::remote::ask_list(bad, 20_000) });
    let inked = s.inked(120);
    let failed: Vec<_> = inked.iter().filter(|l| l.text().contains("farbox:")).collect();
    assert_eq!(failed.len(), 1);
    assert!(failed[0].text().contains("herdr-projects is not found"));
    assert!(failed[0].0.iter().any(|p| p.c == sw::shown::ink::Ink::Muted));
    let narrow = sw::board::view::list::unread_lines(&s.s, 38);
    assert_eq!(narrow.iter().filter(|l| l.text().starts_with(" farbox:")).count(), 1);
    assert!(narrow.iter().all(|l| l.width() <= 38));
    assert!(s.text().contains("Mine"));
    polled(&mut s);
    let theirs = far::theirs(1);
    assert!(s.text().contains(theirs["title"].as_str().unwrap()));
    let y = s.lines().iter().position(|l| l.contains("All machines │")).unwrap();
    s.click(y as u16);
    s.press(&["alt+m"]);
    assert_eq!(s.s.scope, "*");
    told(&mut s, vec![]);
    assert!(sw::board::update::remotes::polls(&s.s));
    assert!(s.text().contains("Mine"));
    polled(&mut s);
    assert_eq!(s.s.scope, "*");
    assert!(s.text().contains(theirs["title"].as_str().unwrap()));
}

#[test]
fn reopening_a_saved_single_machine_view_preserves_both_drafts_and_their_recipient() {
    use serde_json::json;
    use sw::board::{job::Job, run::{prefs, start}, state::{Away, Ctx}};
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "otherbox" }), ..Default::default() });
    let far = far::Far::new(&w.base);
    far.tasks("otherbox", "1.2.41", json!([far::theirs(1)]));
    let mut before = open(&w.root, 40);
    before.s.scope = "otherbox".into();
    before.s.input.set_text("hello otherbox");
    before.s.draft_away = Some(Away { text: "earlier draft".into(), to: String::new(), cwd: w.root_str(), warned: false, unaddressed: false });
    prefs::save(&before.s);
    let ctx = Ctx { cwd: w.root_str(), ..Default::default() };
    let after = start::view(ctx.clone(), &w.root);
    assert!(after.value().is_empty());
    prefs::save(&after);
    let mut s = common::board::Board { s: start::view(ctx, &w.root), rows: 40, cols: 120, closed: false, theme: sw::board::theme::Theme::default_dark(true) };
    polled(&mut s);
    assert_eq!(s.s.scope, "*");
    let recipient = sw::board::update::heads::machine_id("otherbox");
    assert_eq!(s.s.draft_away.as_ref().unwrap().to, recipient);
    s.press(&["ctrl+z"]);
    assert!(s.s.value().is_empty(), "cannot restore these words for the local coordinator");
    s.s.sel = recipient;
    s.press(&["space", "ctrl+z"]);
    assert_eq!(s.s.value(), "hello otherbox");
    prefs::save(&s.s);
    let saved = prefs::read(false);
    assert_eq!(saved["away"]["text"], "hello otherbox");
    assert_eq!(saved["legacyAway"]["text"], "earlier draft");
    let fx = s.hold("enter");
    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Job::Dispatch { machine, text, .. }) if machine.label == "otherbox" && text == "hello otherbox")), "{fx:?}");
    s.press(&["ctrl+z"]);
    assert!(s.s.value().is_empty(), "the earlier draft stays local when the VM is the active recipient");
    s.press(&["space", "ctrl+z"]);
    assert_eq!(s.s.value(), "earlier draft");
}


#[test]
fn failed_discovery_is_distinct_from_an_empty_machine_list() {
    let w = world();
    std::fs::create_dir_all(&w.fake.dir).unwrap();
    let reply = w.fake.dir.join("machines.json");
    for bad in ["unavailable", "{}", "{\"error\":\"not ready\"}"] {
        std::fs::write(&reply, bad).unwrap();
        assert!(sw::remote::listed_machines().is_none(), "{bad}");
    }
    std::fs::write(&reply, r#"{"result":{"machines":[]}}"#).unwrap();
    assert_eq!(sw::remote::listed_machines(), Some(vec![]));
}


#[test]
fn parked_draft_recipient_is_independent_of_the_view_saved_at_shutdown() {
    use serde_json::json;
    use sw::board::{job::Job, run::{prefs, start}, state::Ctx};
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a,vm-b", "coordinator.agent": "claude" }), ..Default::default() });
    let far = far::Far::new(&w.base);
    for host in ["vm-a", "vm-b"] { far.tasks(host, "1.2.41", json!([far::theirs(1)])); }
    let remote = sw::board::update::heads::machine_id("vm-a");
    let local = sw::board::update::top::all_id();
    let ctx = Ctx { cwd: w.root_str(), ..Default::default() };
    for popup in [false, true] {
        for scope in ["vm-b", "vm-a", "", "*", "absent"] {
            for (recipient, known, chosen) in [("", false, &local), ("", true, &local), (&remote, false, &remote), (&remote, true, &remote)] {
                let mut away = json!({ "text": "parked", "to": recipient, "cwd": w.root_str() });
                if known { away["recipientKnown"] = json!(true); }
                sw::store::files::write_json(&prefs::file(popup), &json!({ "scope": scope, "away": away })).unwrap();
                let ctx = Ctx { popup, ..ctx.clone() };
                let first = start::view(ctx.clone(), &w.root);
                prefs::save(&first); // opening and saving again before discovery must not invent a recipient
                let mut b = common::board::Board { s: start::view(ctx, &w.root), rows: 40, cols: 120, closed: false, theme: sw::board::theme::Theme::default_dark(true) };
                polled(&mut b);
                assert_eq!(b.s.draft_away.as_ref().unwrap().to, recipient, "{popup}/{scope}/{recipient}/{known}");
                b.press(&["ctrl+z"]);
                if recipient.is_empty() && known {
                    assert_eq!(b.s.value(), "parked", "{popup}/{scope}/{recipient}/{known}, sel={}, reply={}, message={}", b.s.sel, b.s.reply, b.s.msg);
                } else {
                    assert!(b.s.value().is_empty(), "{popup}/{scope}/{recipient}/{known}");
                    if recipient.is_empty() { assert!(b.s.msg.contains("Choose"), "{}", b.s.msg); }
                    assert!(b.s.value().is_empty(), "the refused undo leaves the input empty");
                    b.s.sel = chosen.clone();
                    b.press(&["space", "ctrl+z"]);
                    assert_eq!(b.s.value(), "parked", "{popup}/{scope}/{recipient}/{known}, sel={}, reply={}, message={}", b.s.sel, b.s.reply, b.s.msg);
                }
                let fx = b.hold("enter");
                if chosen == &local {
                    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Job::CoordSend { text, .. }) if text == "parked")), "{fx:?}");
                    assert!(fx.iter().all(|e| !matches!(e, Effect::Run(Job::Dispatch { .. }))));
                } else {
                    assert!(fx.iter().any(|e| matches!(e, Effect::Run(Job::Dispatch { machine, text, .. }) if machine.label == "vm-a" && text == "parked")), "{fx:?}");
                }
            }
        }
    }
}
