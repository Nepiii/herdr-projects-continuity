//! A failed check with a long output: the detail kept on the task still shows the one failing test, and names the
//! file that keeps the whole output.
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;

#[test]
fn a_long_tap_run_with_one_failure_in_the_middle_keeps_that_line_and_the_whole_output() {
    let check = "for i in $(seq 1 2200); do if [ $i = 1100 ]; then echo \"not ok $i - the one that breaks\"; else echo \"ok $i - a test that passes, with a name long enough to fill the output\"; fi; done; exit 1";
    let w = world_with(Opts { repo: true, settings: json!({ "review.rounds": 0 }), repo_settings: Some(json!({ "check.command": check })), ..Default::default() });
    w.script(json!({ "worker": [{ "note": "Done." }] }));
    let id = w.add("Fails in the middle");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "failed", "{}", t.at("failure"));
    let detail = t.at("failure").t("detail");
    let file = sw::store::files::dir_of(&id).join(sw::store::check_output::FILE);
    assert!(detail.contains("not ok 1100 - the one that breaks"), "{detail}");
    assert!(detail.contains(&format!("Whole output: {}", file.display())), "{detail}");
    assert!(detail.contains("ok 1 - ") && detail.contains("ok 2200 - ") && detail.contains("lines left out"), "{detail}");
    assert!(detail.len() < 65536);
    let whole = std::fs::read_to_string(&file).unwrap();
    assert_eq!(whole.lines().count(), 2200);
    assert!(whole.contains("ok 1099 - ") && whole.contains("not ok 1100 - "));
}
