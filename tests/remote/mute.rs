//! A machine that answered, then stopped: its tasks stay on both boards where they were, each saying when it was last
//! seen (the one that waits for you still under Needs you), an action on one still says why it cannot go, a board
//! opened while it is silent shows its last list, and `herdr-projects machines` says since when it does not answer and
//! lists its last outages with how long each lasted.
use crate::common;
use crate::far;
use common::board::{open, web_as};
use common::*;
use far::{theirs, Far};
use serde_json::json;
use sw::board::update::{update, Event};
use sw::json::*;
use sw::remote::outages::when;

const DOWN: &str = "ssh: connect to host vm-a port 22: Connection refused\n";
fn ask(b: &mut common::board::Board, label: &str) {
    let m = sw::remote::machines().into_iter().find(|m| m.label == label).unwrap();
    let a = sw::remote::ask_list(&m, 20000);
    update(&mut b.s, Event::Remote { label: label.into(), answer: a });
}
/// What `herdr-projects machines` says of vm-a (this machine's own line as if found).
fn machines() -> String {
    let m = sw::remote::machines().into_iter().find(|m| m.label == "vm-a").unwrap();
    let here = json!({ "label": "mac", "here": true, "ok": true, "version": "1", "shell": "/bin/sh" });
    sw::remote::check::say(&json!({ "here": here, "machines": [sw::remote::check::asked(&m, 20000)], "off": false }))
}
fn waits_for_you() -> serde_json::Value {
    let mut t = theirs(1);
    t["title"] = json!("Which port");
    t["state"] = json!("blocked"); t["kind"] = json!("question"); t["stage"] = json!("progress"); t["msg"] = json!("Which port should it use?");
    t
}

#[test]
fn a_machine_that_stops_answering_keeps_its_tasks_on_screen_marked_with_when_they_were_last_seen() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "vm-a" }), ..Default::default() });
    let far = Far::new(&w.base);
    w.add("Mine");
    far.tasks("vm-a", "0.2.0", json!([waits_for_you(), theirs(2)]));
    let seen = sw::clock::now();
    let mut s = open(&w.root, 34);
    update(&mut s.s, Event::Machines(sw::remote::machines()));
    while s.s.scope != "*" { s.press(&["alt+m"]); }
    ask(&mut s, "vm-a");
    assert!(s.text().contains("Which port") && s.text().contains("Theirs 2"), "{}", s.text());
    assert!(!s.text().contains("last seen"), "{}", s.text());

    // it stops answering five minutes later: its tasks stay, each says when it was last seen, one line says since when
    sw::clock::advance(5 * 60000);
    let down = sw::clock::now();
    far.ends("vm-a", "list", "", DOWN, 255);
    ask(&mut s, "vm-a");
    let all = s.screen(140).iter().map(|l| l.split('│').next().unwrap_or("").trim().to_string()).collect::<Vec<_>>().join(" ");
    assert!(all.contains("Which port") && all.contains("Theirs 2") && all.contains("Mine"), "{all}");
    assert!(all.contains(&format!("last seen {}", when(seen, down))), "{all}");
    assert!(all.contains(&format!("vm-a does not answer since {} (cannot connect (it refused the connection)): its tasks as last seen at {}.", when(down, down), when(seen, down))), "{all}");
    assert!(!all.contains("its tasks cannot be read"), "{all}");
    // the one that waits for you is still under Needs you
    let needs: Vec<String> = s.s.grouped.iter().filter(|(g, _)| g == "needs you").flat_map(|(_, r)| r.iter().map(|r| r.t("title"))).collect();
    assert_eq!(needs, vec!["Which port"]);
    // asked again and still silent: nothing changes, nothing is a message
    let msg = s.s.msg.clone();
    ask(&mut s, "vm-a");
    assert!(s.text().contains("Which port") && s.s.msg == msg);

    // an action on one of its tasks says why it does not go
    s.s.sel = "vm-a:far/2".into(); s.load();
    far.ends("vm-a", "do", "", DOWN, 255);
    let pin = sw::board::keys::by_name("pin").unwrap().keys[0];
    s.press(&[pin]);
    assert_eq!(s.s.msg, "vm-a did not answer: cannot connect (it refused the connection)");

    // a board opened while it is silent shows the list it last sent
    let mut again = open(&w.root, 34);
    update(&mut again.s, Event::Machines(sw::remote::machines()));
    while again.s.scope != "*" { again.press(&["alt+m"]); }
    ask(&mut again, "vm-a");
    let text = again.screen(140).join("\n");
    assert!(text.contains("Which port") && text.contains("last seen"), "{text}");

    // the web board shows them too, with when they were last seen, and says why above the list
    let mut b = web_as(&w, "t", "board", json!({ "role": "watch" })).unwrap();
    for _ in 0..4 { if b.at("flags").s("scope") == "*" { break; } b = web_as(&w, "t", "press", json!({ "id": "scope", "role": "watch" })).unwrap(); }
    far::answered("t", 1);
    let b = web_as(&w, "t", "board", json!({ "role": "watch" })).unwrap();
    assert_eq!(b.at("flags").s("scope"), "*");
    let rows: Vec<serde_json::Value> = b.at("list").arr("groups").iter().flat_map(|g| g.arr("rows").to_vec()).collect();
    let says = |title: &str| rows.iter().find(|r| r.s("title") == title).map(|r| r.arr("says").iter().map(|p| p.t("t")).collect::<String>()).unwrap_or_default();
    assert!(says("Which port").starts_with("last seen "), "{} {:?} {rows:?}", b.at("flags"), b.at("list").at("unread"));
    assert!(b.at("list").arr("unread").iter().any(|u| u.s("line").contains("does not answer since") && u.i("seenAt") > 0), "{:?}", b.at("list").at("unread"));

    // `machines` says since when it does not answer; once it answers again, the outage is listed with how long it lasted
    let said = machines();
    assert!(said.contains(&format!("no answer since {} (", when(down, sw::clock::now()))), "{said}");
    sw::clock::advance(12 * 60000);
    far.tasks("vm-a", "0.2.0", json!([waits_for_you(), theirs(2)]));
    ask(&mut s, "vm-a");
    assert!(!s.screen(140).join("\n").contains("last seen"), "{}", s.text());
    let said = machines();
    assert!(said.contains(&format!("last outages: {} → {} (12m)", when(down, sw::clock::now()), when(down + 12 * 60000, sw::clock::now()))), "{said}");
    assert!(!said.contains("no answer since"), "{said}");
}
