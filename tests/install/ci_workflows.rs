//! The repo's own workflows, read as the board reads them (sw::land::triggers): a pull request into main runs only
//! ci.yml's `check`, on Linux, so it never waits for macOS; the macOS check runs in release.yml, on each version's
//! tag, and only the macOS build jobs wait for it, each attaching its own file; every release job's name starts with its platform, the
//! word install-release.sh looks for; and every job runs on one of GitHub's own runners, never on a machine of ours, so
//! a pull request from outside reaches none (docs/ci.md).
use std::path::{Path, PathBuf};
use sw::land::triggers::{parse, runs_for, Flow, Pr, Runs};

fn dir() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows") }
fn text(f: &str) -> String { std::fs::read_to_string(dir().join(f)).unwrap() }
fn all() -> Vec<(String, String, Flow)> {
    let mut v: Vec<_> = std::fs::read_dir(dir()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|f| f.ends_with(".yml") || f.ends_with(".yaml")).collect();
    v.sort();
    v.into_iter().map(|f| { let t = text(&f); let w = parse(&f, &t); (f, t, w) }).collect()
}
/// The block of job `id` in a workflow's text: from its line to the next job's.
fn job<'a>(t: &'a str, id: &str) -> &'a str {
    let body = &t[t.find(&format!("\n  {id}:\n")).unwrap_or_else(|| panic!("no job {id}")) + 1..];
    let end = body.match_indices("\n  ").find(|(i, _)| body[i + 3..].starts_with(|c: char| c != ' ' && c != '\n')).map(|(i, _)| i);
    &body[..end.unwrap_or(body.len())]
}

#[test]
fn a_pull_request_waits_for_the_linux_check_only() {
    let pr = Pr { base: "main", branch: "work/15-x", files: Some(vec!["src/main.rs".into()]) };
    let mut jobs = vec![];
    for (f, t, w) in all() {
        if runs_for(&w, &pr) == Runs::Never { continue; }
        assert!(!t.lines().any(|l| !l.trim_start().starts_with('#') && l.contains("macos-")), "{f} runs for a pull request and needs macOS");
        jobs.extend(w.jobs.iter().map(|j| format!("{f}: {}", j.name)));
    }
    assert_eq!(jobs, ["ci.yml: check"]);
}

#[test]
fn the_mac_checks_each_version_and_holds_back_only_its_own_files() {
    let t = text("release.yml");
    let w = parse("release.yml", &t);
    assert_eq!(runs_for(&w, &Pr { base: "main", branch: "work/15-x", files: None }), Runs::Never);
    assert!(w.on.iter().any(|(e, f)| e == "push" && f.iter().any(|(k, v)| k == "tags" && v == &["v*"])), "{:?}", w.on);
    for j in &w.jobs { assert!(j.name.starts_with("linux ") || j.name.starts_with("macos "), "{}", j.name); }
    assert!(job(&t, "macos-check").contains("runs-on: macos-latest") && job(&t, "macos-check").contains("npm run check plan-sandbox"));
    // each macOS target attaches its own file, after the check, and no job waits for the two of them
    let mac = job(&t, "macos");
    assert!(mac.contains("needs: [macos-missing, macos-check]\n") && mac.contains("fail-fast: false") && !mac.contains("\n    if:"), "{mac}");
    assert!(mac.contains("uses: ./.github/actions/build") && mac.contains("gh release upload"), "{mac}");
    assert!(!regex::Regex::new(r"needs: (macos\n|\[.*\bmacos[,\]])").unwrap().is_match(&t), "a job that needs `macos` waits for both targets");
    for linux in ["linux", "linux-publish"] {
        assert!(!job(&t, linux).contains("needs: macos") && !job(&t, linux).contains("macos-"), "{linux} waits for nothing of macOS:\n{}", job(&t, linux));
    }
    assert!(t.contains("options: [all, linux, macos]"), "install-release.sh starts it again with only=<os>");
    assert!(t.contains("run-name: Release ${{ inputs.tag || github.ref_name }}"), "install-release.sh finds a tag's runs by it");
}

#[test]
fn every_job_runs_on_one_of_githubs_runners_never_on_a_machine_of_ours() {
    let hosted = regex::Regex::new(r"^\s*runs-on: (ubuntu|macos)-latest\s*$").unwrap();
    for (f, t, _) in all() {
        for l in t.lines().filter(|l| l.trim_start().starts_with("runs-on:")) { assert!(hosted.is_match(l), "{f}: {l}"); }
    }
    // the same holds for the actions the workflows use
    let actions = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/actions");
    for a in std::fs::read_dir(&actions).unwrap().flatten() {
        let t = std::fs::read_to_string(a.path().join("action.yml")).unwrap();
        assert!(!t.contains("self-hosted") && !t.contains("on the VM"), "{}", a.path().display());
    }
}

#[test]
fn the_install_report_gets_no_machines_name_and_no_diagnostic() {
    // the repo is public: its jobs' names and logs are read by anyone
    let t = text("install-report.yml");
    let inputs = &t[t.find("    inputs:\n").unwrap()..t.find("\npermissions:").unwrap()];
    assert_eq!(inputs.lines().filter(|l| l.starts_with("      ") && !l.starts_with("        ")).map(str::trim).collect::<Vec<_>>(), ["version:", "outcome:"]);
    assert!(!t.contains("inputs.machine") && !t.contains("inputs.why"), "{t}");
}
