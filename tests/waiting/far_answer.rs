//! Your answer to a task of another machine, given from this board: the board's own job builds what goes there, and
//! the task's machine notes it exactly as an answer given on the spot (its words in said-by.jsonl by "you", and the
//! journal's `answered` by jean).
use super::{at_work, pane};
use super::measures::journal;
use crate::common::{self, *};
use common::pilot::{in_pane, ok};
use serde_json::{json, Value};
use sw::json::*;

/// A stand-in for ssh that keeps what this board sent and answers as a machine that took it.
fn stand_in(w: &World) -> std::path::PathBuf {
    let (ssh, sent) = (w.base.join("ssh"), w.base.join("ssh-sent"));
    std::fs::write(&ssh, format!("#!/bin/sh\necho \"$2\" >> {}\necho '{{\"ok\":true,\"msg\":\"Sent\"}}'\n", sent.display())).unwrap();
    std::fs::set_permissions(&ssh, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    unsafe { std::env::set_var("HERDR_PROJECTS_SSH", &ssh) };
    sent
}
/// The last request this board sent to the other machine's door.
fn last_sent(sent: &std::path::Path) -> Value {
    let line = std::fs::read_to_string(sent).unwrap();
    serde_json::from_slice(&sw::util::unbase64(line.lines().last().unwrap().split_whitespace().last().unwrap()).unwrap()).unwrap()
}
fn said_by(id: &str) -> Vec<Value> { sw::store::files::read_lines(&sw::store::files::dir_of(id).join("said-by.jsonl")).into_iter().filter(|e| e.s("by") != "board").collect() }
fn head(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect() }

#[test]
fn an_answer_given_from_another_machines_board_is_noted_there_as_yours_with_its_words_and_its_answered() {
    let w = world();
    let vm = sw::remote::Machine { id: "vm".into(), target: "me@vm".into(), session: String::new(), label: "vm".into() };
    for (n, structured) in [(0, false), (1, true)] {
        let (id, _) = at_work(&w, false, 3);
        in_pane(&w, task(&id).at("link").s("pane"));
        ok(&["report", &id, "--state", "blocked", "--motif", "acces", "--msg", "Which token?", "--question", "Which token do I use?", "--suggest", "The staging token.", "--pourquoi", "Production is off limits."]);
        pane(&w, &id, "done", true);
        assert_eq!(journal(&id).len(), 1, "asked once");
        // the board on this machine (a key, a job of its own) answers the task it hears from vm
        let sent = stand_in(&w);
        let words = format!("Use the staging token, round {n}.");
        let job = if structured {
            sw::board::job::Job::Far { machine: vm.clone(), host: "vm".into(), action: "decision".into(), req: json!({ "id": id, "text": words, "question": task(&id).at("question") }), quiet: false }
        } else {
            sw::board::job::Job::Far { machine: vm.clone(), host: "vm".into(), action: "tell".into(), req: json!({ "id": id, "text": words, "boardReply": true, "fresh": false }), quiet: false }
        };
        sw::board::job::run(job);
        unsafe { std::env::remove_var("HERDR_PROJECTS_SSH") };
        // vm's door takes what came (this world plays vm)
        let req = last_sent(&sent);
        assert_eq!(req.s("by"), "you");
        sw::clock::advance(5_000);
        let answer = sw::remote::door("do", &req).unwrap();
        assert!(answer.b("ok"), "{answer}");
        let given = sw::actions::talk::jean_message(&words);
        let noted = said_by(&id);
        let last = noted.last().unwrap_or_else(|| panic!("nothing noted: {noted:?}"));
        assert_eq!((last.s("by"), last.s("head")), ("you", head(&given).as_str()), "{noted:?}");
        let events = journal(&id);
        assert_eq!(events.len(), 2, "{events:?}");
        assert_eq!((events[1].s("event"), events[1].s("by"), events[1].s("machine")), ("answered", "jean", sw::util::hostname().as_str()));
    }
}
