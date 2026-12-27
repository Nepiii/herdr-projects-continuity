//! [real programs] `scripts/install-release.sh`, which installs a release for the user who runs it and puts the old
//! program back when the new one fails: run with sh in a scratch folder of its own, a board home whose launcher runs a
//! fake program (a shell script that says its version, updates itself from the release folder it is given, and lists
//! tasks), and a fake `gh` that serves releases from a folder. A release is installed after its checksum is checked,
//! with the old program kept as `.avant-v<version>`; a run again, or one for an older release, does nothing; a wrong
//! checksum changes nothing; a release that says another version, or whose board does not start, is taken out again
//! and the old program put back, its `.version` with it; every outcome is a line in keeper.log.
use std::path::{Path, PathBuf};
use std::process::Command;

static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub(crate) const ASSET: &str = "herdr-projects-linux-aarch64";

fn exec(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}
pub(crate) fn read(p: &Path) -> String { std::fs::read_to_string(p).unwrap_or_default() }
/// A fake program of version `v`: `version`, `update <v>` from $HERDR_PROJECTS_RELEASES, `list` (which fails when
/// `list_ok` is false), and `install-note` and `coordinator`, written down in $CALLS.
fn prog(v: &str, said: &str, list_ok: bool) -> String {
    format!("#!/bin/sh\n# {v}\ncase \"$1\" in\n  install-note|coordinator) echo \"$*\" >> \"$CALLS\" ;;\n  version) echo \"herdr-projects {said} ($0)\" ;;\n  update) s=\"${{HERDR_PROJECTS_RELEASES#file://}}/download/v$2/$(basename \"$0\")\"; cp \"$s\" \"$0.new\" && chmod +x \"$0.new\" && mv \"$0.new\" \"$0\" && {{ [ ! -e \"$0.version\" ] || echo \"$2\" > \"$0.version\"; }} ;;\n  list) {} ;;\nesac\n", if list_ok { "echo '[]'" } else { "exit 1" })
}
pub(crate) struct Bench { pub base: PathBuf, pub exe: PathBuf, pub log: PathBuf }
/// A fake `gh`: every call written in `asked`; `release view` says the file `latest`; `api` (the releases) serves
/// releases.json, or else each tag of the file `tags` holding this machine's file (fails when `api-down` is there);
/// `api repos/o/r` (the repo itself) serves repo.json, or else a repo in order, and fails with what `repo-error` says;
/// the update script of a tag (`contents/scripts/install-release.sh?ref=<tag>`) is the file `script-<tag>`, and fails
/// with GitHub's own JSON when `script-down` is there;
/// `run list` serves runs.json and `run view <id>` run-<id>.json; each through the real `jq` with the script's own
/// `-q`. `release download` copies a release's folder, and fails when the file `offline` is there.
const GH: &str = r#"#!/bin/sh
B='@B@'
echo "$*" >> "$B/asked"
q=""; prev=""; for a in "$@"; do [ "$prev" = -q ] && q=$a; prev=$a; done
releases() {
  if [ -e "$B/releases.json" ]; then cat "$B/releases.json"
  else printf '['; sed 's/.*/{"tag_name":"&","draft":false,"prerelease":false,"assets":[{"name":"@A@"}]}/' "$B/tags" | paste -sd, -; printf ']'; fi
}
case "$1 $2" in
  'release view') cat "$B/latest" ;;
  'api repos/o/r') [ -e "$B/repo-error" ] && { cat "$B/repo-error" >&2; exit 1; }
    { cat "$B/repo.json" 2>/dev/null || echo '{"archived":false,"full_name":"o/r"}'; } | jq -r "$q" ;;
  'api repos/o/r/contents/scripts/install-release.sh?ref=v'*) [ -e "$B/script-down" ] && { echo '{"message":"Not Found"}'; exit 1; }
    cat "$B/script-${2##*=}" ;;
  'api '*) [ -e "$B/api-down" ] && exit 1; releases | jq -r "$q" ;;
  'run list') { cat "$B/runs.json" 2>/dev/null || echo '[]'; } | jq -r "$q" ;;
  'run view') jq -r "$q" "$B/run-$3.json" ;;
  'workflow run') exit 0 ;;
  'release download') [ -e "$B/offline" ] && exit 1; to=$(printf '%s
' "$@" | tail -n 1); [ -d "$B/rel/$3" ] && cp "$B/rel/$3"/* "$to"/ ;;
  *) exit 1 ;;
esac
"#;
/// Version 1.2.45 installed, its `.version` beside it; releases 1.2.46 (good), 1.2.47 (says 1.2.40), 1.2.48 (its
/// board does not start) and 1.2.49 (its checksum wrong) in a folder `gh` serves; `latest` names the newest.
pub(crate) fn bench() -> Bench {
    let base = std::env::temp_dir().join(format!("sw-install-release-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&base);
    let exe = base.join("plugin/bin").join(ASSET);
    exec(&exe, &prog("1.2.45", "1.2.45", true));
    std::fs::write(base.join("plugin/bin").join(format!("{ASSET}.version")), "1.2.45\n").unwrap();
    exec(&base.join("sw/data/bin/herdr-projects"), &format!("#!/bin/sh\nexec '{}' \"$@\"\n", exe.display()));
    for (v, said, ok) in [("1.2.46", "1.2.46", true), ("1.2.47", "1.2.40", true), ("1.2.48", "1.2.48", false), ("1.2.49", "1.2.49", true)] {
        let f = base.join(format!("rel/v{v}/{ASSET}"));
        exec(&f, &prog(v, said, ok));
        let sum = if v == "1.2.49" { "0".repeat(64) } else { sw::install::sha256(&f).unwrap() };
        std::fs::write(base.join(format!("rel/v{v}/{ASSET}.sha256")), format!("{sum}  {ASSET}\n")).unwrap();
    }
    std::fs::write(base.join("latest"), "v1.2.46\n").unwrap();
    std::fs::write(base.join("tags"), "v1.2.46\n").unwrap();
    exec(&base.join("bin/gh"), &GH.replace("@B@", &base.display().to_string()).replace("@A@", ASSET));
    let log = base.join("sw/data/keeper.log");
    Bench { base, exe, log }
}
/// Runs the script with `args`: its exit code and what it said.
pub(crate) fn run(b: &Bench, args: &[&str]) -> (i32, String) { run_telling(b, args, "tools") }
/// The same, with TELL_PROJECT naming the project whose coordinator is told ("": none).
pub(crate) fn run_telling(b: &Bench, args: &[&str], project: &str) -> (i32, String) {
    let _one = crate::common::one_at_a_time(); // other tests of install.rs change PATH and HOME
    // the copy a timer runs when the test put one there, else the repo's own
    let installed = b.base.join("sw/data/bin/install-release.sh");
    let script = if installed.exists() { installed } else { Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/install-release.sh") };
    let path = format!("{}:{}", b.base.join("bin").display(), std::env::var("PATH").unwrap_or_default());
    let o = Command::new("sh").arg(script).args(args).env("PATH", path).env("HOME", b.base.join("home"))
        .env("HERDR_PROJECTS_HOME", b.base.join("sw")).env("TMPDIR", &b.base).env("REPO", "o/r").env("TELL_PROJECT", project).env("CALLS", b.base.join("calls")).output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}
/// Makes `v` the newest release, holding this machine's file, as GitHub's newest and in the list of releases.
fn newest(b: &Bench, v: &str) { for f in ["latest", "tags"] { std::fs::write(b.base.join(f), format!("{v}\n")).unwrap(); } }
pub(crate) fn calls(b: &Bench) -> String { read(&b.base.join("calls")) }
pub(crate) fn says(b: &Bench) -> String { read(&b.exe).lines().nth(1).unwrap_or_default().trim_start_matches("# ").to_string() }
fn kept(b: &Bench, v: &str) -> PathBuf { PathBuf::from(format!("{}.avant-v{v}", b.exe.display())) }
fn version_file(b: &Bench) -> String { read(&PathBuf::from(format!("{}.version", b.exe.display()))).trim().to_string() }

#[test]
fn real_programs_a_release_is_installed_once_and_never_goes_back() {
    let b = bench();
    let (code, said) = run(&b, &["latest"]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(says(&b), "1.2.46", "{said}");
    assert_eq!(version_file(&b), "1.2.46");
    assert!(read(&kept(&b, "1.2.46")).contains("# 1.2.45"), "the old program is kept");
    assert!(read(&b.log).contains(" install installed 1.2.46 (was 1.2.45)"), "{}", read(&b.log));
    assert_eq!(calls(&b), "install-note installed 1.2.46 1.2.45\n", "the event in measures.jsonl, and no one told");
    assert!(read(&b.base.join("asked")).contains(&format!("release download v1.2.46 -R o/r -p {ASSET} -p {ASSET}.sha256")));
    // again, by its number or as the newest, and an older release: nothing, the kept copy as it was
    for v in ["1.2.46", "v1.2.46", "latest", "1.2.44"] {
        let (code, said) = run(&b, &[v]);
        assert!(code == 0 && said.contains("nothing to do") && says(&b) == "1.2.46", "{v}: {said}");
    }
    assert!(read(&kept(&b, "1.2.46")).contains("# 1.2.45"));
    // put back by hand
    let (code, said) = run(&b, &["rollback", "1.2.46"]);
    assert!(code == 0 && says(&b) == "1.2.45" && version_file(&b) == "1.2.45", "{said}");
    assert!(read(&b.log).contains("put back the program kept before 1.2.46: 1.2.45"));
    // a second install keeps the first copy, never written again
    std::fs::write(kept(&b, "1.2.46"), read(&kept(&b, "1.2.46")).replace("# 1.2.45", "# 1.2.45 first")).unwrap();
    assert_eq!(run(&b, &["1.2.46"]).0, 0);
    assert!(read(&kept(&b, "1.2.46")).contains("# 1.2.45 first"));
}

#[test]
fn real_programs_a_release_that_fails_is_taken_out_and_the_old_program_put_back() {
    for (v, why) in [("1.2.47", "expected herdr-projects 1.2.47, it says: herdr-projects 1.2.40"), ("1.2.48", "the board does not start")] {
        let b = bench();
        let (code, said) = run(&b, &[v]);
        assert_eq!(code, 1, "{v}: {said}");
        assert!(said.contains(&format!("::error::{why}")) && said.contains("put back 1.2.45"), "{v}: {said}");
        assert_eq!(says(&b), "1.2.45", "{v}: the old program is back");
        assert_eq!(version_file(&b), "1.2.45", "{v}: and its .version");
        assert!(read(&b.log).contains(&format!(" install failed: {why}")), "{v}: {}", read(&b.log));
        assert!(calls(&b).starts_with(&format!("install-note failed {v} 1.2.45 {why}")), "{v}: {}", calls(&b));
    }
    // a wrong checksum: nothing is changed, nothing kept
    let b = bench();
    let (code, said) = run(&b, &["1.2.49"]);
    assert!(code == 1 && said.contains("the checksum of") && says(&b) == "1.2.45" && !kept(&b, "1.2.49").exists(), "{said}");
    assert!(read(&b.log).contains("install failed: the checksum"));
    // a release that is not there, a word that is no version, no copy kept to put back
    let (code, said) = run(&b, &["1.2.50"]);
    assert!(code == 1 && said.contains("cannot download") && says(&b) == "1.2.45", "{said}");
    let (code, said) = run(&b, &["1.2.x"]);
    assert!(code == 1 && said.contains("not a version: 1.2.x"), "{said}");
    let (code, said) = run(&b, &["rollback", "1.2.46"]);
    assert!(code == 1 && said.contains("no copy kept before 1.2.46"), "{said}");
    // no board installed for this user
    std::fs::remove_file(b.base.join("sw/data/bin/herdr-projects")).unwrap();
    let (code, said) = run(&b, &["latest"]);
    assert!(code == 1 && said.contains("no board installed for"), "{said}");
}

#[test]
fn real_programs_two_releases_behind_tells_the_coordinator_named_once() {
    let b = bench();
    std::fs::write(b.base.join("tags"), "v1.2.49\nv1.2.48\nv1.2.47\nv1.2.46\nv1.2.45\nv1.2.44\n").unwrap();
    std::fs::write(b.base.join("latest"), "v1.2.48\n").unwrap();
    // the newest fails: put back, and 4 releases behind
    let (code, said) = run(&b, &["latest"]);
    assert_eq!(code, 1, "{said}");
    let told = "coordinator --project tools tell Outillage : le board de ";
    assert_eq!(calls(&b).matches(told).count(), 1, "{}", calls(&b));
    assert!(calls(&b).contains(" est en 1.2.45, 4 releases de retard sur 1.2.49"), "{}", calls(&b));
    // again: not told twice for the same newest release
    run(&b, &["latest"]);
    assert_eq!(calls(&b).matches(told).count(), 1);
    // one release behind: no one told
    let b = bench();
    std::fs::write(b.base.join("tags"), "v1.2.47\nv1.2.46\n").unwrap();
    let (code, said) = run(&b, &["1.2.46"]);
    assert!(code == 0 && !calls(&b).contains("coordinator"), "{said} {}", calls(&b));
}

#[test]
fn real_programs_with_no_project_named_no_coordinator_is_told_and_keeper_log_says_so_once() {
    let b = bench();
    std::fs::write(b.base.join("tags"), "v1.2.49\nv1.2.48\nv1.2.47\nv1.2.46\nv1.2.45\nv1.2.44\n").unwrap();
    std::fs::write(b.base.join("latest"), "v1.2.48\n").unwrap();
    for _ in 0..2 { assert_eq!(run_telling(&b, &["latest"], "").0, 1); }
    assert!(!calls(&b).contains("coordinator"), "{}", calls(&b));
    let said = "no coordinator told (TELL_PROJECT is not set): Outillage : le board de ";
    assert_eq!(read(&b.log).matches(said).count(), 1, "{}", read(&b.log));    // A project named later still hears it: a run without one kept nothing as told.
    run_telling(&b, &["latest"], "tools");
    assert_eq!(calls(&b).matches("coordinator --project tools tell Outillage : le board de ").count(), 1, "{}", calls(&b));
    run_telling(&b, &["latest"], "tools");
    assert_eq!(calls(&b).matches("coordinator --project tools tell Outillage : le board de ").count(), 1, "told once");
}

#[test]
fn real_programs_each_outcome_is_a_job_on_github_and_a_failure_fails_it() {
    let b = bench();
    assert_eq!(run(&b, &["1.2.46"]).0, 0);
    let asked = read(&b.base.join("asked"));
    assert!(asked.contains("workflow run install-report.yml -R o/r -f version=1.2.46 -f outcome=installed\n"), "{asked}");
    let b = bench();
    assert_eq!(run(&b, &["1.2.48"]).0, 1);
    let asked = read(&b.base.join("asked"));
    assert!(asked.contains("workflow run install-report.yml -R o/r -f version=1.2.48 -f outcome=failed\n"), "{asked}");
    // the repo is public: no machine's name and no raw diagnostic go there, they stay in keeper.log
    let host = std::process::Command::new("hostname").output().unwrap();
    let host = String::from_utf8_lossy(&host.stdout).trim().to_string();
    assert!(!asked.contains(&host) && !asked.contains("machine=") && !asked.contains("why=") && !asked.contains("does not start"), "{asked}");
    assert!(read(&b.base.join("sw/data/keeper.log")).contains("the board does not start"));
    // nothing to do: no job
    let (_, _) = run(&b, &["1.2.44"]);
    assert_eq!(read(&b.base.join("asked")).matches("workflow run").count(), 1);
}

#[test]
fn real_programs_a_release_taken_out_is_not_tried_again_until_a_newer_one() {
    let b = bench();
    newest(&b, "v1.2.48");
    assert_eq!(run(&b, &["latest"]).0, 1);
    for _ in 0..2 {
        let (code, said) = run(&b, &["latest"]);
        assert!(code == 0 && said.contains("1.2.48 was taken out already"), "{said}");
    }
    let asked = read(&b.base.join("asked"));
    assert_eq!(asked.matches("release download v1.2.48").count(), 1, "downloaded once: {asked}");
    assert_eq!(read(&b.log).matches("install failed").count(), 1, "{}", read(&b.log));
    assert_eq!(says(&b), "1.2.45");
    // asked for by its number, it is tried again; a newer release is tried at once
    assert_eq!(run(&b, &["1.2.48"]).0, 1);
    newest(&b, "v1.2.49");
    let (code, said) = run(&b, &["latest"]);
    assert!(code == 1 && said.contains("the checksum of"), "{said}");
}

#[test]
fn real_programs_a_download_that_fails_is_tried_again_at_the_next_run() {
    let b = bench();
    std::fs::write(b.base.join("offline"), "").unwrap();
    let (code, said) = run(&b, &["latest"]);
    assert!(code == 1 && said.contains("cannot download"), "{said}");
    std::fs::remove_file(b.base.join("offline")).unwrap();
    let (code, said) = run(&b, &["latest"]);
    assert!(code == 0 && said.contains("installed 1.2.46") && says(&b) == "1.2.46", "the network back, it is installed: {said}");
}
