//! [real programs] `scripts/install-release.sh` keeps itself on the version of the board that runs: the copy the timer
//! runs (`data/bin/install-release.sh` of a scratch board) becomes the one of that version's tag, after an update and
//! also when the board was already up to date. A copy that cannot be fetched, or is no valid script, changes nothing,
//! is a line in keeper.log and is tried again; one too old to replace itself is never taken; a rollback leaves the
//! next update working; the timer's own files stay as they are.
use super::install_release::{bench, read, run, says, Bench};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

/// The repo's script, told apart by a comment on its last line.
fn script(mark: &str) -> String { format!("{}# {mark}\n", include_str!("../../scripts/install-release.sh")) }
fn installed(b: &Bench) -> PathBuf { b.base.join("sw/data/bin/install-release.sh") }
fn mark(b: &Bench) -> String { read(&installed(b)).lines().last().unwrap_or_default().trim_start_matches("# ").to_string() }
fn put(b: &Bench, file: &str, text: &str) { std::fs::write(b.base.join(file), text).unwrap(); }
/// A board at 1.2.45 whose timer runs an older script; each tag holds its own.
fn with_timer() -> Bench {
    let b = bench();
    std::fs::write(installed(&b), script("old")).unwrap();
    for v in ["v1.2.45", "v1.2.46"] { put(&b, &format!("script-{v}"), &script(v)); }
    b
}
/// Nothing half-written is left beside the script.
fn no_leftover(b: &Bench) {
    let names: Vec<String> = std::fs::read_dir(b.base.join("sw/data/bin")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert_eq!(names.iter().filter(|n| n.starts_with("install-release")).count(), 1, "{names:?}");
}

#[test]
fn real_programs_an_update_brings_the_script_of_the_version_installed() {
    let b = with_timer();
    // a second name on the running file: a script written over in place would change under it
    let running = b.base.join("running");
    std::fs::hard_link(installed(&b), &running).unwrap();
    let (code, said) = run(&b, &["latest"]);
    assert!(code == 0 && says(&b) == "1.2.46" && said.contains("installed 1.2.46"), "{said}");
    assert_eq!(mark(&b), "v1.2.46", "{said}");
    assert_eq!(read(&running), script("old"), "the file that was running is not written to");
    assert!(read(&b.log).contains(" install install-release.sh is now the one of v1.2.46"), "{}", read(&b.log));
    no_leftover(&b);
    // the new one runs, and is not replaced again while it is the right one
    let (file, log) = (std::fs::metadata(installed(&b)).unwrap().ino(), read(&b.log));
    let (code, said) = run(&b, &["latest"]);
    assert!(code == 0 && said.contains("nothing to do"), "{said}");
    assert_eq!((std::fs::metadata(installed(&b)).unwrap().ino(), read(&b.log)), (file, log));
}

#[test]
fn real_programs_an_older_script_on_a_board_up_to_date_is_replaced() {
    let b = with_timer();
    put(&b, "tags", "v1.2.45\n");
    let (code, said) = run(&b, &["latest"]);
    assert!(code == 0 && said.contains("nothing to do"), "{said}");
    assert_eq!((mark(&b), says(&b)), ("v1.2.45".to_string(), "1.2.45".to_string()));
}

#[test]
fn real_programs_a_script_that_cannot_be_fetched_or_is_invalid_changes_nothing_and_is_tried_again() {
    let cut = script("cut"); // cut in the middle of a function
    let cut = &cut[..cut.find("\nafterwards() {").unwrap() - 10];
    for (what, bad, why) in [
        ("no answer", None, "cannot fetch install-release.sh of v1.2.46"),
        ("empty", Some(""), "install-release.sh of v1.2.46 is not a valid script"),
        ("not a script", Some("<html>\n"), "install-release.sh of v1.2.46 is not a valid script"),
        ("cut", Some(cut), "install-release.sh of v1.2.46 is not a valid script"),
    ] {
        let b = with_timer();
        match bad { None => put(&b, "script-down", ""), Some(t) => put(&b, "script-v1.2.46", t) }
        let (code, said) = run(&b, &["latest"]);
        assert!(code == 0 && says(&b) == "1.2.46", "{what}: the board is updated all the same: {said}");
        assert_eq!(read(&installed(&b)), script("old"), "{what}");
        assert_eq!(read(&b.log).matches(why).count(), 1, "{what}: {}", read(&b.log));
        no_leftover(&b);
        // the next run, with nothing to install, tries again
        let _ = std::fs::remove_file(b.base.join("script-down"));
        put(&b, "script-v1.2.46", &script("v1.2.46"));
        assert_eq!(run(&b, &["latest"]).0, 0);
        assert_eq!(mark(&b), "v1.2.46", "{what}");
    }
}

#[test]
fn real_programs_a_rollback_leaves_the_next_update_working() {
    // 1.2.45's own script is from before scripts replaced themselves: taking it would end every later replacement
    let b = with_timer();
    put(&b, "script-v1.2.45", "#!/bin/sh\necho an old script\n");
    assert_eq!(run(&b, &["latest"]).0, 0);
    let (code, said) = run(&b, &["rollback", "1.2.46"]);
    assert!(code == 0 && says(&b) == "1.2.45", "{said}");
    assert_eq!(mark(&b), "v1.2.46");
    // a run that stays on 1.2.45 (the download fails)
    put(&b, "offline", "");
    assert_eq!(run(&b, &["latest"]).0, 1);
    assert_eq!((says(&b), mark(&b)), ("1.2.45".to_string(), "v1.2.46".to_string()), "the old script is not taken");
    assert!(!read(&b.log).contains("of v1.2.45"), "not a failure: {}", read(&b.log));
    std::fs::remove_file(b.base.join("offline")).unwrap();
    let (code, said) = run(&b, &["latest"]);
    assert!(code == 0 && says(&b) == "1.2.46" && mark(&b) == "v1.2.46", "{said}");
}

#[test]
fn real_programs_after_a_rollback_the_script_follows_the_program_down_then_up() {
    let b = with_timer();
    assert_eq!(run(&b, &["latest"]).0, 0);
    assert_eq!(run(&b, &["rollback", "1.2.46"]).0, 0);
    put(&b, "offline", "");
    assert_eq!(run(&b, &["latest"]).0, 1);
    assert_eq!((says(&b), mark(&b)), ("1.2.45".to_string(), "v1.2.45".to_string()));
    std::fs::remove_file(b.base.join("offline")).unwrap();
    assert_eq!(run(&b, &["latest"]).0, 0);
    assert_eq!((says(&b), mark(&b)), ("1.2.46".to_string(), "v1.2.46".to_string()));
}

/// The scripts already installed look for this exact line in every later one: renamed, no machine would take it.
#[test]
fn the_line_installed_scripts_look_for_is_there() {
    assert_eq!(script("").lines().filter(|l| *l == "own_script() {").count(), 1);
}

#[test]
fn real_programs_github_down_keeps_the_script_and_the_twelve_runs_before_it_is_told() {
    let b = with_timer();
    for f in ["repo-error", "api-down", "script-down"] { put(&b, f, "error connecting to api.github.com\n"); }
    for n in 1..=12 {
        assert_eq!(run(&b, &["latest"]).0, 1);
        assert_eq!(super::install_release::calls(&b).matches("illisible 12 fois de suite").count(), usize::from(n == 12), "run {n}");
    }
    assert_eq!((says(&b), read(&installed(&b))), ("1.2.45".to_string(), script("old")));
}

#[test]
fn real_programs_a_release_taken_out_keeps_the_script_of_the_version_put_back() {
    let b = with_timer();
    put(&b, "script-v1.2.48", &script("v1.2.48"));
    let (code, said) = run(&b, &["1.2.48"]);
    assert!(code == 1 && says(&b) == "1.2.45", "{said}");
    assert_eq!(mark(&b), "v1.2.45");
}

#[test]
fn real_programs_the_timer_and_its_settings_stay_as_they_are() {
    let b = with_timer();
    let units = ["home/.config/systemd/user/herdr-projects-update.service", "home/Library/LaunchAgents/herdr-projects.update.plist"];
    for u in units {
        std::fs::create_dir_all(b.base.join(u).parent().unwrap()).unwrap();
        put(&b, u, "REPO=o/r TELL_PROJECT=tools\n");
    }
    assert_eq!(run(&b, &["latest"]).0, 0);
    assert_eq!(mark(&b), "v1.2.46");
    for u in units { assert_eq!(read(&b.base.join(u)), "REPO=o/r TELL_PROJECT=tools\n", "{u}"); }
    // the script comes from the timer's REPO
    assert!(read(&b.base.join("asked")).contains("api repos/o/r/contents/scripts/install-release.sh?ref=v1.2.46 "));
}

#[test]
fn real_programs_run_by_hand_with_no_timer_puts_no_script_there() {
    let b = bench();
    assert_eq!(run(&b, &["latest"]).0, 0);
    assert!(!installed(&b).exists() && !read(&b.base.join("asked")).contains("contents/"));
}
