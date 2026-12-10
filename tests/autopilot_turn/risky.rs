//! A risky task (docs/risk.md) is never autopilot's to say yes to, also under `autopilot.approve yes`.
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::autopilot::care::need_of;
use sw::json::*;

#[test]
fn a_risky_task_is_refused_to_an_autopilot_turn_and_is_no_yes_it_may_give() {
    let w = pilot_world();
    super::in_wake(&w, &["--autopilot.startAtOnce", "no", "--autopilot.approve", "yes"]);
    ok(&["add", "Mine", "--repo", "proj"]);
    let id = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == "Mine").unwrap().t("id");
    sw::store::tasks::set(&id, json!({ "stage": "approval", "risk": { "class": "risqué" } })).unwrap();
    assert_eq!(need_of(&task(&id), true), None);
    assert!(refused(&["approve", &id]).contains("risqué"));
    assert_eq!(task(&id).s("stage"), "approval");
    // A plan that waits is no merge, and an ordinary task is as before.
    sw::store::tasks::set(&id, json!({ "stage": "plan" })).unwrap();
    assert_eq!(need_of(&task(&id), true), Some("yes"));
    sw::store::tasks::set(&id, json!({ "stage": "approval", "risk": { "class": "ordinaire" } })).unwrap();
    assert_eq!(need_of(&task(&id), true), Some("yes"));
    in_pane(&w, "");
}
#[test]
fn under_approve_coordinator_yes_an_autopilot_turn_says_yes_to_a_risky_task_anyway_and_it_is_kept() {
    let w = pilot_world();
    ok(&["set", "approve.coordinator", "yes"]); // yours, in your own shell
    let co = super::in_wake(&w, &["--autopilot.startAtOnce", "no"]);
    ok(&["add", "Mine", "--repo", "proj"]);
    let id = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == "Mine").unwrap().t("id");
    sw::store::tasks::set(&id, json!({ "stage": "approval", "risk": { "class": "risqué" } })).unwrap();
    // Its own setting cannot be changed from its turn.
    refused(&["unset", "approve.coordinator"]);
    assert_eq!(sw::store::settings::lookup::setting_text("approve.coordinator", None), "yes");
    // With no risk review at a high effort on the reviewed commit, its yes is refused (docs/risk-review.md).
    sw::store::tasks::set(&id, json!({ "reviewedHead": "abc1234" })).unwrap();
    assert!(refused(&["approve", &id, "--anyway"]).contains("no risk review"));
    sw::store::tasks::set(&id, json!({ "riskReview": { "head": "abc1234", "meets": true, "effort": "high", "text": "Risques maîtrisés." } })).unwrap();
    ok(&["approve", &id, "--anyway"]);
    let kept = task(&id).arr("coordinatorApprovals").to_vec();
    assert_eq!((kept.len(), kept[0].t("by"), kept[0].at("anyway"), kept[0].s("risk")), (1, co.name(), &json!(true), "risqué"), "{kept:?}");
    assert_ne!(task(&id).s("stage"), "approval");
    in_pane(&w, "");
}
#[test]
fn under_approve_coordinator_yes_an_autopilot_turn_still_may_not_answer_a_plan_or_a_permission() {
    let w = pilot_world();
    ok(&["set", "approve.coordinator", "yes"]);
    super::in_wake(&w, &["--autopilot.startAtOnce", "no"]);
    ok(&["add", "Mine", "--repo", "proj"]);
    let id = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == "Mine").unwrap().t("id");
    for stage in [json!({ "stage": "plan" }), json!({ "stage": "asks", "kind": "permission" })] {
        sw::store::tasks::set(&id, stage.clone()).unwrap();
        let e = refused(&["approve", &id]);
        assert!(e.contains("Refused in an autopilot wake"), "{stage}: {e}");
        assert_eq!(task(&id).s("stage"), stage.s("stage"));
    }
    in_pane(&w, "");
}
