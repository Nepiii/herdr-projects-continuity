//! [real programs] `scripts/install-release.sh` when releases have no file for this machine, each seen to (release.yml
//! publishes one platform at a time, the macOS files only once the macOS check passed): the newest release that holds
//! it is installed; its run still going changes nothing; a job of this platform that failed in it is a line in
//! keeper.log and the coordinator told, once; no run waiting and none failed (one that waited too long in
//! GitHub's queue while the machine was off) starts release.yml again for this platform alone, 3 times at most, and
//! then the coordinator is told. The fake `gh` runs the script's own `jq` filters on GitHub's JSON.
use super::install_release::{bench, calls, read, run, says, Bench, ASSET};
use serde_json::{json, Value};

const URL: &str = "https://github.com/o/r/actions/runs";
const TOLD: &str = "coordinator --project tools tell Outillage : la release v1.2.47 n'a pas de fichier linux";

/// 1.2.46 holds this machine's file, 1.2.47 (the newest) only the macOS ones; `runs`: release.yml's runs, newest first,
/// each (id, status, title) with the jobs of its own (name, conclusion, steps run).
fn late(runs: &[(u64, &str, &str, &[(&str, &str, usize)])]) -> Bench {
    let b = bench();
    let rel = |t: &str, files: &[&str]| json!({ "tag_name": t, "draft": false, "prerelease": false, "assets": files.iter().map(|f| json!({ "name": f })).collect::<Vec<_>>() });
    let all = json!([rel("v1.2.47", &["herdr-projects-macos-aarch64"]), rel("v1.2.46", &[ASSET, "herdr-projects-macos-aarch64"]),
        json!({ "tag_name": "v1.2.49", "draft": true, "prerelease": false, "assets": [{ "name": ASSET }] })]);
    std::fs::write(b.base.join("releases.json"), all.to_string()).unwrap();
    std::fs::write(b.base.join("latest"), "v1.2.47\n").unwrap();
    let list: Vec<Value> = runs.iter().map(|(id, st, title, _)| json!({ "databaseId": id, "status": st, "url": format!("{URL}/{id}"), "displayTitle": title })).collect();
    std::fs::write(b.base.join("runs.json"), Value::from(list).to_string()).unwrap();
    for (id, _, _, jobs) in runs {
        let jobs: Vec<Value> = jobs.iter().map(|(n, c, steps)| json!({ "name": n, "conclusion": c, "steps": vec![json!({ "name": "s" }); *steps] })).collect();
        std::fs::write(b.base.join(format!("run-{id}.json")), json!({ "jobs": jobs }).to_string()).unwrap();
    }
    b
}
fn asked(b: &Bench) -> String { read(&b.base.join("asked")) }
const AGAIN: &str = "workflow run release.yml -R o/r --ref main -f tag=v1.2.47 -f only=linux";

#[test]
fn real_programs_the_newest_release_with_this_machines_file_is_installed_and_a_late_one_waits_while_it_runs() {
    let b = late(&[(9, "in_progress", "Release v1.2.470", &[]), (8, "queued", "Release v1.2.47", &[])]);
    let (code, said) = run(&b, &["latest"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(says(&b), "1.2.46", "not the draft, not the one without this machine's file: {said}");
    assert!(said.contains(&format!("v1.2.47 has no linux file yet, its release still runs: {URL}/8")), "{said}");
    assert!(!asked(&b).contains("workflow run release.yml") && !calls(&b).contains("coordinator"), "{}\n{}", asked(&b), calls(&b));
}

#[test]
fn real_programs_a_failed_job_of_this_platform_is_written_down_and_told_once() {
    let jobs: &[(&str, &str, usize)] = &[("linux check", "success", 4), ("linux aarch64-unknown-linux-musl", "failure", 6), ("macos check", "failure", 5)];
    let b = late(&[(9, "completed", "Release v1.2.47", jobs), (7, "completed", "Release v1.2.46", &[])]);
    assert_eq!(run(&b, &["latest"]).0, 0);
    let log = read(&b.log);
    assert!(log.contains(&format!(" install v1.2.47 has no linux file: son run de release a échoué (linux aarch64-unknown-linux-musl) : {URL}/9")), "{log}");
    assert_eq!(calls(&b).matches(TOLD).count(), 1, "{}", calls(&b));
    assert!(calls(&b).contains("reste en 1.2.46 ; son run de release a échoué"), "{}", calls(&b));
    assert!(!asked(&b).contains("workflow run release.yml"), "not started again: {}", asked(&b));
    run(&b, &["latest"]);
    assert_eq!(calls(&b).matches(TOLD).count(), 1, "told once for that release");
}

#[test]
fn real_programs_a_release_without_this_machines_file_is_told_to_a_project_named_after_a_run_with_none() {
    let jobs: &[(&str, &str, usize)] = &[("linux aarch64-unknown-linux-musl", "failure", 6)];
    let b = late(&[(9, "completed", "Release v1.2.47", jobs), (7, "completed", "Release v1.2.46", &[])]);
    for _ in 0..2 { assert_eq!(super::install_release::run_telling(&b, &["latest"], "").0, 0); }
    assert!(!calls(&b).contains("coordinator"), "{}", calls(&b));
    assert_eq!(read(&b.log).matches(" install v1.2.47 has no linux file").count(), 1, "said once: {}", read(&b.log));
    run(&b, &["latest"]);
    assert_eq!(calls(&b).matches(TOLD).count(), 1, "{}", calls(&b));
    run(&b, &["latest"]);
    assert_eq!(calls(&b).matches(TOLD).count(), 1, "told once");
}

#[test]
fn real_programs_a_run_that_never_ran_here_is_started_again_three_times_then_told() {
    // a job that waited past GitHub's 24 hours in the queue ends with no step run; the other platform's failure is not ours
    let jobs: &[(&str, &str, usize)] = &[("linux aarch64-unknown-linux-musl", "failure", 0), ("macos check", "failure", 5)];
    for runs in [vec![(9, "completed", "Release v1.2.47", jobs)], vec![]] {
        let b = late(&runs);
        for n in 1..=3 {
            assert_eq!(run(&b, &["latest"]).0, 0);
            assert_eq!(asked(&b).matches(AGAIN).count(), n, "{}", asked(&b));
        }
        assert!(read(&b.log).contains(" install started release.yml again for v1.2.47, linux only (before: "), "{}", read(&b.log));
        assert!(!calls(&b).contains("coordinator"), "{}", calls(&b));
        run(&b, &["latest"]);
        assert_eq!(asked(&b).matches(AGAIN).count(), 3, "3 times at most");
        assert_eq!(calls(&b).matches(TOLD).count(), 1, "{}", calls(&b));
        assert!(calls(&b).contains("release.yml relancé 3 fois pour linux, toujours sans fichier"), "{}", calls(&b));
    }
}

#[test]
fn real_programs_the_other_macos_files_failed_build_is_not_this_macs() {
    // each macOS file is published on its own: this Mac's never got a runner, the other one's build failed
    let other: &[(&str, &str, usize)] = &[("macos check", "success", 5), ("macos x86_64-apple-darwin", "failure", 6), ("macos aarch64-apple-darwin", "cancelled", 0)];
    let own: &[(&str, &str, usize)] = &[("macos x86_64-apple-darwin", "cancelled", 0), ("macos aarch64-apple-darwin", "failure", 6)];
    let check: &[(&str, &str, usize)] = &[("macos check", "failure", 5)];
    const MAC: &str = "herdr-projects-macos-aarch64";
    for (jobs, failed) in [(other, None), (own, Some("macos aarch64-apple-darwin")), (check, Some("macos check"))] {
        let b = late(&[(9, "completed", "Release v1.2.47", jobs)]);
        // the same board on an Apple Silicon Mac, the release holding only the other Mac's file
        std::fs::rename(&b.exe, b.exe.with_file_name(MAC)).unwrap();
        let launcher = b.base.join("sw/data/bin/herdr-projects");
        std::fs::write(&launcher, read(&launcher).replace(ASSET, MAC)).unwrap();
        let rel = |t: &str, f: &str| json!({ "tag_name": t, "draft": false, "prerelease": false, "assets": [{ "name": f }] });
        std::fs::write(b.base.join("releases.json"), json!([rel("v1.2.47", "herdr-projects-macos-x86_64"), rel("v1.2.45", MAC)]).to_string()).unwrap();
        let (code, said) = run(&b, &["latest"]);
        assert_eq!(code, 0, "{said}");
        let again = asked(&b).contains("workflow run release.yml -R o/r --ref main -f tag=v1.2.47 -f only=macos");
        let log = read(&b.log);
        match failed {
            None => assert!(again && !log.contains("has no macos file"), "{log}"),
            Some(j) => assert!(!again && log.contains(&format!("v1.2.47 has no macos file: son run de release a échoué ({j})")), "{log}"),
        }
    }
}

#[test]
fn real_programs_no_one_is_told_of_a_release_the_machine_already_has_or_is_past() {
    // 22/12/2026: "la release v1.2.73 n'a pas de fichier macos, … reste en 1.2.73", on a machine already at 1.2.73
    let failed: &[(&str, &str, usize)] = &[("linux aarch64-unknown-linux-musl", "failure", 6)];
    for (installed, told) in [("1.2.73", 0), ("1.2.74", 0), ("1.2.72", 1)] {
        for (runs, again) in [(vec![(9, "completed", "Release v1.2.73", failed)], 0), (vec![], 3)] {
            let b = late(&runs);
            std::fs::write(&b.exe, read(&b.exe).replace("1.2.45", installed)).unwrap();
            let rel = |t: &str, f: &str| json!({ "tag_name": t, "draft": false, "prerelease": false, "assets": [{ "name": f }] });
            std::fs::write(b.base.join("releases.json"), json!([rel("v1.2.73", "herdr-projects-macos-aarch64"), rel("v1.2.71", ASSET)]).to_string()).unwrap();
            for _ in 0..5 { let (code, said) = run(&b, &["latest"]); assert_eq!(code, 0, "{said}"); }
            assert_eq!(calls(&b).matches("la release v1.2.73 n'a pas de fichier").count(), told, "{installed}: {}", calls(&b));
            assert_eq!(read(&b.log).matches("v1.2.73 has no linux file").count(), told, "{installed}: {}", read(&b.log));
            assert_eq!(asked(&b).matches("-f tag=v1.2.73 -f only=linux").count(), again, "{installed}: started again all the same: {}", asked(&b));
        }
    }
}

#[test]
fn real_programs_releases_that_cannot_be_read_start_nothing_again() {
    let b = late(&[]);
    std::fs::write(b.base.join("api-down"), "").unwrap();
    let (code, said) = run(&b, &["1.2.46"]);
    assert_eq!(code, 0, "{said}");
    assert!(!asked(&b).contains("workflow run release.yml") && !calls(&b).contains("coordinator"), "{}", asked(&b));
    let (code, said) = run(&b, &["latest"]);
    assert!(code == 1 && said.contains("cannot read the newest release of o/r that holds"), "{said}");
}

#[test]
fn real_programs_every_late_release_is_seen_to_not_only_the_newest() {
    // the machine off for days: 1.2.47 and 1.2.48 both without its file, their runs gone past GitHub's 24 hours unrun
    let unrun: &[(&str, &str, usize)] = &[("linux aarch64-unknown-linux-musl", "failure", 0)];
    let b = late(&[(9, "completed", "Release v1.2.48", unrun), (8, "completed", "Release v1.2.47", unrun)]);
    let rel = |t: &str, files: &[&str]| json!({ "tag_name": t, "draft": false, "prerelease": false, "assets": files.iter().map(|f| json!({ "name": f })).collect::<Vec<_>>() });
    let all = json!([rel("v1.2.48", &[]), rel("v1.2.47", &["herdr-projects-macos-aarch64"]), rel("v1.2.46", &[ASSET]), rel("v1.2.45", &[ASSET])]);
    std::fs::write(b.base.join("releases.json"), all.to_string()).unwrap();
    std::fs::write(b.base.join("latest"), "v1.2.48\n").unwrap();
    assert_eq!(run(&b, &["latest"]).0, 0);
    for v in ["1.2.47", "1.2.48"] {
        assert_eq!(asked(&b).matches(&format!("workflow run release.yml -R o/r --ref main -f tag=v{v} -f only=linux\n")).count(), 1, "{v}: {}", asked(&b));
    }
    assert!(!asked(&b).contains("-f tag=v1.2.46 ") && !asked(&b).contains("-f tag=v1.2.45 "), "those hold its file");
    // later 1.2.47's own run fails for real: told for that one, and 1.2.48 is still waited for
    let failed: &[(&str, &str, usize)] = &[("linux aarch64-unknown-linux-musl", "failure", 6)];
    std::fs::write(b.base.join("run-8.json"), json!({ "jobs": failed.iter().map(|(n, c, s)| json!({ "name": n, "conclusion": c, "steps": vec![json!({}); *s] })).collect::<Vec<_>>() }).to_string()).unwrap();
    std::fs::write(b.base.join("runs.json"), json!([{ "databaseId": 10, "status": "queued", "url": format!("{URL}/10"), "displayTitle": "Release v1.2.48 (linux)" },
        { "databaseId": 8, "status": "completed", "url": format!("{URL}/8"), "displayTitle": "Release v1.2.47 (linux)" }]).to_string()).unwrap();
    let (_, said) = run(&b, &["latest"]);
    assert_eq!(calls(&b).matches(TOLD).count(), 1, "{}", calls(&b));
    assert!(said.contains("v1.2.48 has no linux file yet, its release still runs"), "{said}");
    assert_eq!(asked(&b).matches("workflow run release.yml").count(), 2, "nothing more started: {}", asked(&b));
}
