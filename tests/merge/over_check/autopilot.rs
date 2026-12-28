//! A yes over the board's failed check given by a coordinator in an autopilot turn: under `approve.coordinator yes` it is
//! yours there too, at the review limit as well, held to the same conditions; under `no`, and over any other failure, refused.
use super::*;
use common::pilot::{coordinators_can_run, in_pane, ok, refused};

/// The same-commit case, and a coordinator of the repo in its wake.
fn woken() -> (World, String) {
    let (w, id) = same_commit();
    cli(&["set", "coordinator.agent", "claude"]).unwrap();
    coordinators_can_run(&w);
    crate::autopilot_turn::in_wake(&w, &[]);
    (w, id)
}
#[test]
fn it_gives_that_yes_also_at_the_review_limit() {
    for limit in [false, true] {
        let (w, id) = woken();
        let ran = checks(&w);
        if limit { set(&id, json!({ "blocked": { "motif": "limite-revue", "msg": "7" } })).unwrap(); }
        assert!(refused(&["approve", &id, "--anyway"]).contains("say why"));
        ok(&["approve", &id, "--anyway", "--why", WHY]);
        in_pane(&w, "");
        let t = settle(&id);
        assert_eq!((t.s("stage"), merges(&w).len(), checks(&w)), ("done", 1, ran), "{limit}: {} {}", t.s("msg"), t.at("failure"));
        assert_eq!(t.arr("coordinatorApprovals")[0].s("why"), WHY);
    }
}
#[test]
fn github_red_another_failure_or_no_such_setting_stays_refused() {
    let (w, id) = woken();
    let yes = ["approve", id.as_str(), "--anyway", "--why", WHY];
    github(&w, &id, json!([check("ci", "FAILURE")]), json!([]));
    assert!(refused(&yes).contains("GitHub's checks failed on it: ci"));
    github(&w, &id, json!([check("ci", "SUCCESS")]), json!([]));
    let was = task(&id).at("failure").clone();
    set(&id, json!({ "failure": { "stage": "push", "title": "Could not push the branch", "detail": "x" } })).unwrap();
    assert!(refused(&yes).contains("The gate's override is the human's only"));
    set(&id, json!({ "failure": was })).unwrap();
    in_pane(&w, ""); ok(&["set", "approve.coordinator", "no"]);
    in_pane(&w, &common::pilot::pane_of(&common::pilot::proj(&w)));
    assert!(refused(&yes).contains("The gate's override is the human's only"));
    in_pane(&w, "");
    settle(&id);
    assert_eq!((task(&id).s("stage"), merges(&w).len()), ("failed", 0));
}
