//! A done task archived while its clean-up was put off (its space in use) is tried again by the same rules: once the
//! space is free its worktree and branch go, as for any done task. A space id, and a pane id, herdr handed to another
//! checkout and another terminal since are not its own: left alone, and nothing of theirs keeps it.
use crate::common;
use common::*;
use serde_json::json;
use std::path::Path;
use sw::json::*;

#[test]
fn an_archived_task_whose_clean_up_was_put_off_is_cleaned_up_once_its_space_is_free() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() });
    // a command of yours in a pane you split off in its space keeps it in use
    let t = super::merged(&w, 1, |t| { let mine = sw::herdr::Herdr::new(None).pane_split(t.at("link").s("pane"), t.s("worktree"), "right", &[]).unwrap().t("pane_id"); super::pane(&w, &mine, |p| p["busy"] = json!(true)); });
    let id = t.t("id");
    assert_eq!(super::pass(&w, &id), 1);
    assert!(super::open_and_kept(&w, &t), "{}", super::kept(&task(&id)));
    // archived: its space closes; the command went with it
    sw::actions::archive::archive(&id).unwrap();
    w.patch(|s| for p in s["panes"].as_array_mut().unwrap() { p["busy"] = json!(false); });
    // the space's id is handed to another checkout of yours meanwhile
    let old = t.at("link").t("workspace");
    // and its pane's id to an agent of another terminal, at work there
    let (pane, seq) = (t.at("link").t("pane"), w.state().i("seq") + 1);
    w.patch(|s| {
        s["workspaces"].as_array_mut().unwrap().push(json!({ "workspace_id": old, "label": "yours", "cwd": "/elsewhere", "worktree": { "checkout_path": "/elsewhere" } }));
        s["panes"].as_array_mut().unwrap().push(json!({ "pane_id": pane, "workspace_id": old, "tab_id": "t-yours", "terminal_id": "term_other", "cwd": "/elsewhere",
            "agent": { "kind": "claude", "name": "someone-else", "status": "working", "seq": seq, "args": [] } }));
        s["seq"] = json!(seq);
    });
    assert_eq!(super::pass(&w, &id), 1);
    let c = task(&id);
    assert!(c.b("archivedAt") && c.b("cleaned") && !c.b("tidy") && !c.b("kept"), "{}", super::kept(&c));
    assert!(!Path::new(t.s("worktree")).exists());
    assert_eq!(git(&w.root, &["branch", "--list", "work/*"]), "");
    assert!(w.state().arr("workspaces").iter().any(|x| x.s("workspace_id") == old && x.s("label") == "yours"), "{:?}", w.state().at("workspaces"));
    assert_eq!(super::pass(&w, &id), 0, "and then it is over");
}
