//! [real programs] The update program (`scripts/install-release.sh`) that can no longer read the newest release of its
//! repo: archived, renamed or gone, it tells the coordinator at once, one `Outillage` line as for a machine behind, and
//! never concludes "nothing to do"; a network that is down is told only after 12 runs in a row. Recorded on the Mac:
//! its repo archived on 10/12/2026, it said "1.2.57 is there: nothing to do" for nine days, and nobody knew.
use crate::install::install_release::{bench, calls, read, run, run_telling, says, Bench};

const TOLD: &str = "coordinator --project tools tell Outillage : le board de ";
fn told(b: &Bench) -> usize { calls(b).matches(TOLD).count() }
fn put(b: &Bench, file: &str, text: &str) { std::fs::write(b.base.join(file), text).unwrap(); }
fn gone(b: &Bench, file: &str) { std::fs::remove_file(b.base.join(file)).unwrap(); }
/// The board on the newest release its repo has: what the Mac was in.
fn up_to_date() -> Bench {
    let b = bench();
    put(&b, "tags", "v1.2.45\n");
    put(&b, "latest", "v1.2.45\n");
    b
}

#[test]
fn real_programs_an_archived_or_renamed_repo_is_told_once_and_is_never_nothing_to_do() {
    for (file, text, why) in [
        ("repo.json", r#"{"archived":true,"full_name":"o/r"}"#, "dépôt archivé"),
        ("repo.json", r#"{"archived":false,"full_name":"o/r-next"}"#, "dépôt renommé en o/r-next"),
        ("repo-error", "gh: Not Found (HTTP 404)\n", "dépôt introuvable"),
    ] {
        let b = up_to_date();
        put(&b, file, text);
        for _ in 0..3 {
            let (code, said) = run(&b, &["latest"]);
            assert!(code != 0 && !said.contains("nothing to do") && said.contains("::error::"), "{why}: {code} {said}");
        }
        assert_eq!(told(&b), 1, "{why}: {}", calls(&b));
        assert!(calls(&b).contains(&format!(" est en 1.2.45 et ne sait plus lire la dernière release de o/r ({why})")), "{}", calls(&b));
        assert_eq!(read(&b.log).matches("told the tools coordinator").count(), 1, "{}", read(&b.log));
        // the repo in order again: nothing to do, and the next time it goes it is told again
        gone(&b, file);
        let (code, said) = run(&b, &["latest"]);
        assert!(code == 0 && said.contains("nothing to do"), "{why}: {said}");
        put(&b, file, text);
        run(&b, &["latest"]);
        assert_eq!(told(&b), 2, "{why}: {}", calls(&b));
    }
}

#[test]
fn real_programs_an_archived_repo_still_gives_the_release_it_holds_and_is_told() {
    let b = bench();
    put(&b, "repo.json", r#"{"archived":true,"full_name":"o/r"}"#);
    let (code, said) = run(&b, &["latest"]);
    assert!(code == 0 && says(&b) == "1.2.46", "{said}");
    assert!(calls(&b).contains(" est en 1.2.46 et ne sait plus lire"), "{}", calls(&b));
}

#[test]
fn real_programs_with_no_project_named_an_archived_repo_is_told_to_the_one_named_later() {
    let b = up_to_date();
    put(&b, "repo.json", r#"{"archived":true,"full_name":"o/r"}"#);
    for _ in 0..2 { run_telling(&b, &["latest"], ""); }
    assert_eq!((told(&b), read(&b.log).matches("no coordinator told").count()), (0, 1), "{}", read(&b.log));
    run(&b, &["latest"]);
    assert_eq!(told(&b), 1, "{}", calls(&b));
}

#[test]
fn real_programs_a_network_down_is_told_only_after_twelve_runs_in_a_row() {
    let b = up_to_date();
    let down = |yes: bool| for f in ["repo-error", "api-down"] { if yes { put(&b, f, "error connecting to api.github.com\n") } else { gone(&b, f) } };
    down(true);
    for _ in 0..11 { assert_eq!(run(&b, &["latest"]).0, 1); }
    assert_eq!(told(&b), 0, "{}", calls(&b));
    // read once: the count starts again
    down(false);
    assert_eq!(run(&b, &["latest"]).0, 0);
    down(true);
    for _ in 0..11 { run(&b, &["latest"]); }
    assert_eq!(told(&b), 0, "{}", calls(&b));
    for _ in 0..3 { run(&b, &["latest"]); }
    assert_eq!(told(&b), 1, "{}", calls(&b));
    assert!(calls(&b).contains("ne sait plus lire la dernière release de o/r (illisible 12 fois de suite)"), "{}", calls(&b));
}
