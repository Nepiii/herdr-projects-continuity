//! [real programs] `scripts/tag-release.sh`, which gives every merge on main its release: run with sh, git and python3
//! in a scratch folder of its own, a clone of a bare `origin` whose main holds the two manifests a version pull
//! request raises (Cargo.toml, herdr-plugin.toml), a Cargo.lock and a package.json, and a fake `gh` that writes down
//! what it is asked. Two versions that are not the same string (whatever the plugin's holds: lines, spaces, the number
//! twice, a line of text that would read wrong) tag nothing and start nothing, with an error that lists them;
//! package.json is not compared; a version above every tag is tagged on main's tip and its release started; else the
//! newest tag is left as it is when nothing delivered changed since, and raised by one in a commit on top of main's tip
//! that main never gets (its protection would refuse it), tagged and released when something did, again from the tags
//! as they are when another run made that tag meanwhile.
use proptest::prelude::*;
use std::path::{Path, PathBuf};
use std::process::Command;

const CARGO: &str = "[package]\nname = \"x\"\nversion.workspace = true\n\n[workspace.package]\nversion = \"1.2.40\"\n";
const PLUGIN: &str = "id = \"x\"\nversion = \"1.2.40\"\n";
const PACKAGE: &str = "{\n  \"name\": \"x\",\n  \"version\": \"1.2.40\"\n}\n";
/// The workspace's two crates, and a dependency from the registry that happens to have the same version.
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"dep\"\nversion = \"1.2.40\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\n[[package]]\nname = \"x\"\nversion = \"1.2.40\"\ndependencies = [\n \"dep\",\n]\n\n[[package]]\nname = \"x-core\"\nversion = \"1.2.40\"\n";
static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn git(cwd: &Path, a: &[&str]) -> String {
    let o = Command::new("git").args(a).current_dir(cwd).env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").output().unwrap();
    assert!(o.status.success(), "git {a:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}
fn write(p: &Path, t: &str) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); }
/// A commit on origin's main, made in a clone of its own, that writes each (file, text).
fn land(base: &Path, files: &[(&str, &str)], msg: &str) {
    let c = base.join(format!("land-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    git(base, &["clone", "-q", "origin.git", c.to_str().unwrap()]);
    for (f, t) in files { write(&c.join(f), t); }
    git(&c, &["add", "-A"]);
    git(&c, &["commit", "-q", "-m", msg]);
    git(&c, &["push", "-q", "origin", "HEAD:main"]);
}
/// `origin` with the manifests on main, the tags in `tags` on that commit, and `work`, its clone the script runs in;
/// a `gh` that writes each call down. A file `then` in the folder is run once, by origin, at the first push it gets.
fn bench(cargo: &str, plugin: &str, package: &str, tags: &[&str]) -> PathBuf {
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let base = std::env::temp_dir().join(format!("sw-tag-release-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("bin")).unwrap();
    git(&base, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
    land(&base, &[("Cargo.toml", cargo), ("herdr-plugin.toml", plugin), ("package.json", package), ("Cargo.lock", LOCK), ("src/main.rs", "fn main() {}\n")], "start");
    for t in tags { git(&base.join("origin.git"), &["tag", t, "main"]); }
    git(&base, &["clone", "-q", "origin.git", "work"]);
    let gh = format!("#!/bin/sh\necho \"$*\" >> '{}'\n", base.join("asked").display());
    let hook = format!("#!/bin/sh\n[ -f '{b}/then' ] || exit 0\nmv '{b}/then' '{b}/then.ran'\n(unset GIT_DIR GIT_QUARANTINE_PATH GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES; sh '{b}/then.ran') >&2\nexit 1\n", b = base.display());
    use std::os::unix::fs::PermissionsExt;
    for (f, t) in [(base.join("bin/gh"), gh), (base.join("origin.git/hooks/pre-receive"), hook)] {
        std::fs::write(&f, t).unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    base
}
/// Runs the script in `work`: its exit code, what it said, and what `gh` was asked.
fn run(base: &Path) -> (i32, String, String) {
    let _one = crate::common::one_at_a_time(); // other tests of install.rs change PATH and HOME
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/tag-release.sh");
    let path = format!("{}:{}", base.join("bin").display(), std::env::var("PATH").unwrap_or_default());
    let o = Command::new("sh").arg(script).current_dir(base.join("work")).env("PATH", path).env("GH_REPO", "o/r")
        .env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1").output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    (o.status.code().unwrap_or(-1), said, std::fs::read_to_string(base.join("asked")).unwrap_or_default())
}
/// The commit tag `t` names in origin, and main's.
fn at(base: &Path, r: &str) -> String { git(&base.join("origin.git"), &["rev-parse", r]) }
/// Whether origin has tag `t`.
fn has(base: &Path, t: &str) -> bool { git(&base.join("origin.git"), &["tag", "-l", t]) == t }
/// A file as origin has it at `r` (a branch or a tag).
fn on(base: &Path, r: &str, f: &str) -> String { git(&base.join("origin.git"), &["show", &format!("{r}:{f}")]) }
/// A TOML basic string holding `s`.
fn toml_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() { match c { '"' => out.push_str("\\\""), '\\' => out.push_str("\\\\"), '\n' => out.push_str("\\n"), '\t' => out.push_str("\\t"), c => out.push(c) } }
    out + "\""
}
/// The plugin says `v`, Cargo.toml 1.2.40: tagged and released exactly when `v` is that same string.
fn holds(v: &str) {
    let b = bench(CARGO, &format!("id = \"x\"\nversion = {}\n", toml_str(v)), PACKAGE, &[]);
    let (code, said, asked) = run(&b);
    if v == "1.2.40" {
        assert!(code == 0 && has(&b, "v1.2.40") && asked.contains("workflow run release.yml"), "{v:?}: {said} {asked}");
    } else {
        assert_eq!(code, 1, "{v:?}: {said}");
        assert!(asked.is_empty() && git(&b.join("origin.git"), &["tag"]).is_empty(), "{v:?}: nothing tagged nor asked of GitHub, asked {asked}");
        assert!(said.contains("Cargo.toml=\"1.2.40\"") && said.contains(&format!("herdr-plugin.toml={}", toml_str(v))), "{v:?}: {said}");
    }
}

#[test]
fn real_programs_the_plugin_version_tags_only_when_it_is_the_same_string() {
    for v in ["1.2.40\n1.2.40", "1.2.40\n", " 1.2.40", "1.2.40 ", "1.2.41", "", "1.2.4", "v1.2.40", "1.2.40\t1.2.40"] { holds(v); }
    let pieces = prop::sample::select(vec!["1.2.40", "1.2.40", "\n", " ", "\t", "1", ".", "v", "0"]);
    let config = ProptestConfig { cases: 24, failure_persistence: None, max_shrink_iters: 40, ..ProptestConfig::default() };
    let rng = proptest::test_runner::TestRng::from_seed(proptest::test_runner::RngAlgorithm::ChaCha, &[7u8; 32]);
    let mut t = proptest::test_runner::TestRunner::new_with_rng(config, rng);
    t.run(&prop::collection::vec(pieces, 1..4), |p| { holds(&p.concat()); Ok(()) }).unwrap();
}

#[test]
fn real_programs_a_text_line_or_package_json_changes_nothing() {
    // A multi-line value in herdr-plugin.toml holds a line `version = "1.2.40"` before its real version, 1.2.41.
    let plugin = "id = \"x\"\nnote = \"\"\"\nversion = \"1.2.40\"\n\"\"\"\nversion = \"1.2.41\"\n";
    let b = bench(CARGO, plugin, PACKAGE, &[]);
    let (code, said, asked) = run(&b);
    assert!(code == 1 && said.contains("herdr-plugin.toml=\"1.2.41\"") && asked.is_empty() && !has(&b, "v1.2.41"), "{said} {asked}");
    // a version missing from one of them
    let (code, said, asked) = run(&bench(CARGO, "id = \"x\"\n", PACKAGE, &[]));
    assert!(code == 1 && said.contains("herdr-plugin.toml=none") && asked.is_empty(), "{said} {asked}");
    // package.json behind the two manifests: not compared, the release goes
    let (code, said, asked) = run(&bench(CARGO, PLUGIN, "{\"version\": \"1.2.39\"}", &[]));
    assert!(code == 0 && asked.contains("workflow run release.yml --ref v1.2.40 -f tag=v1.2.40"), "{said} {asked}");
}

#[test]
fn real_programs_a_new_version_is_tagged_and_released_and_a_tag_there_is_left() {
    // A comment after the section's name is still that section.
    let cargo = CARGO.replace("[workspace.package]", "[workspace.package] # the crates' own");
    let b = bench(&cargo, PLUGIN, PACKAGE, &[]);
    let (code, said, asked) = run(&b);
    assert_eq!(code, 0, "{said}");
    assert_eq!(at(&b, "v1.2.40"), at(&b, "main"), "on main's tip");
    assert!(asked.contains("workflow run release.yml --ref v1.2.40 -f tag=v1.2.40"), "{asked}");
    // a crate of its own: [package].version
    let (code, said, asked) = run(&bench("[package]\nname = \"x\"\nversion = \"1.2.40\"\n", PLUGIN, PACKAGE, &[]));
    assert!(code == 0 && asked.contains("release.yml --ref v1.2.40"), "{said} {asked}");
    let b = bench(CARGO, PLUGIN, PACKAGE, &["v1.2.40"]);
    let (code, said, asked) = run(&b);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("nothing delivered changed") && !has(&b, "v1.2.41") && !asked.contains("workflow run"), "{asked}");
}

/// Origin with v1.2.40 tagged, then `files` merged on main; the script run: its code and words, what gh was asked.
fn after_merge(files: &[(&str, &str)]) -> (PathBuf, i32, String, String) {
    let b = bench(CARGO, PLUGIN, PACKAGE, &["v1.2.40"]);
    land(&b, files, "Merge one");
    let (code, said, asked) = run(&b);
    (b, code, said, asked)
}
fn subject(b: &Path, r: &str) -> String { git(&b.join("origin.git"), &["log", "-1", "--format=%s", r]) }

#[test]
fn real_programs_a_merge_of_delivered_code_tags_a_version_commit_main_never_gets() {
    let (b, code, said, asked) = after_merge(&[("src/main.rs", "fn main() { println!(); }\n")]);
    assert_eq!(code, 0, "{said}");
    assert_eq!(subject(&b, "main"), "Merge one", "nothing pushed on main: {said}");
    assert!(on(&b, "main", "Cargo.toml").contains("version = \"1.2.40\""));
    assert_eq!(subject(&b, "v1.2.41"), "Version 1.2.41", "{said}");
    assert_eq!(at(&b, "v1.2.41^"), at(&b, "main"), "made on main's tip");
    assert!(git(&b.join("origin.git"), &["log", "-1", "--format=%b", "v1.2.41"]).contains("- Merge one"));
    assert!(on(&b, "v1.2.41", "Cargo.toml").contains("[workspace.package]\nversion = \"1.2.41\""));
    assert!(on(&b, "v1.2.41", "herdr-plugin.toml").contains("version = \"1.2.41\""));
    assert!(on(&b, "v1.2.41", "package.json").contains("\"version\": \"1.2.41\""));
    let lock = on(&b, "v1.2.41", "Cargo.lock");
    assert!(lock.contains("name = \"x\"\nversion = \"1.2.41\"") && lock.contains("name = \"x-core\"\nversion = \"1.2.41\""), "{lock}");
    assert!(lock.contains("name = \"dep\"\nversion = \"1.2.40\"\nsource"), "a dependency of the same version is not the workspace's: {lock}");
    assert!(asked.contains("workflow run release.yml --ref v1.2.41 -f tag=v1.2.41") && !asked.contains("v1.2.40 -f tag"), "{asked}");
    // run again on the same main: the newest tag was made on it and nothing changed since
    let (code, said, asked) = run(&b);
    assert!(code == 0 && said.contains("v1.2.41 is there already and nothing delivered changed"), "{said}");
    assert_eq!(asked.matches("workflow run").count(), 1, "one release only: {asked}");
    // the next merge: raised from the newest tag, though main still says 1.2.40, and made on main's new tip
    land(&b, &[("src/a.rs", "a")], "Merge two");
    let (code, said, asked) = run(&b);
    assert!(code == 0 && at(&b, "v1.2.42^") == at(&b, "main"), "{said}");
    assert!(on(&b, "v1.2.42", "herdr-plugin.toml").contains("version = \"1.2.42\"") && on(&b, "main", "herdr-plugin.toml").contains("1.2.40"));
    let body = git(&b.join("origin.git"), &["log", "-1", "--format=%b", "v1.2.42"]);
    assert!(body.contains("- Merge two") && !body.contains("Merge one"), "only what is new since v1.2.41: {body}");
    assert!(asked.contains("release.yml --ref v1.2.42"), "{asked}");
}

#[test]
fn real_programs_a_merge_of_docs_tests_or_workflows_only_releases_nothing() {
    let files = [("docs/a.md", "x"), ("tests/a.rs", "x"), (".github/workflows/a.yml", "x"), ("README.md", "x"), ("package.json", "{}"), ("scripts/check.sh", "x")];
    let (b, code, said, asked) = after_merge(&files);
    assert!(code == 0 && said.contains("nothing delivered changed"), "{said}");
    assert!(!has(&b, "v1.2.41") && !asked.contains("workflow run"), "{asked}");
    // a .md file inside the code is delivered (a prompt the program holds), and so are the linker and run.sh
    for f in ["crates/core/src/voice/prompt.md", "scripts/linker.sh", "bin/run.sh"] {
        let (b, code, said, _) = after_merge(&[(f, "x")]);
        assert!(code == 0 && at(&b, "v1.2.41^") == at(&b, "main"), "{f}: {said}");
    }
}

#[test]
fn real_programs_another_run_made_the_tag_meanwhile_one_version_holds_both_merges() {
    let b = bench(CARGO, PLUGIN, PACKAGE, &["v1.2.40"]);
    land(&b, &[("src/a.rs", "a")], "Merge one");
    // origin refuses the script's first push of v1.2.41: meanwhile a second merge landed and another run tagged it
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/tag-release.sh");
    let (o, w, other) = (b.join("origin.git"), b.join("then-clone"), b.join("other-run"));
    let then = format!("git clone -q '{o}' '{w}'\ncd '{w}'\necho b > src/b.rs\ngit add -A\ngit -c user.name=t -c user.email=t@t commit -q -m 'Merge two'\ngit push -q origin HEAD:main\ngit clone -q '{o}' '{other}'\ncd '{other}'\nsh '{s}'\n",
        o = o.display(), w = w.display(), other = other.display(), s = script.display());
    write(&b.join("then"), &then);
    let (code, said, asked) = run(&b);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("v1.2.41 was made meanwhile") && said.contains("v1.2.41 is there already and nothing delivered changed"), "{said}");
    assert_eq!(subject(&b, "main"), "Merge two");
    assert_eq!(at(&b, "v1.2.41^"), at(&b, "main"), "the other run's tag holds both merges");
    assert!(!has(&b, "v1.2.42"));
    assert_eq!(asked.matches("workflow run").count(), 1, "one release: {asked}");
    // origin refuses the tag for another reason (rights, a rule): the run stops and says so, no release
    let (b, _, _, _) = after_merge(&[("src/a.rs", "a")]);
    let b2 = bench(CARGO, PLUGIN, PACKAGE, &["v1.2.40"]);
    land(&b2, &[("src/a.rs", "a")], "Merge one");
    write(&b2.join("then"), "true\n");
    let (code, said, asked) = run(&b2);
    assert!(code == 1 && said.contains("could not push the tag v1.2.41") && !has(&b2, "v1.2.41") && !asked.contains("workflow run"), "{said}");
    assert!(has(&b, "v1.2.41"));
}

#[test]
fn real_programs_a_version_pull_request_is_tagged_as_it_is_when_above_every_tag() {
    let b = bench(CARGO, PLUGIN, PACKAGE, &["v1.2.40"]);
    let (c, p) = (CARGO.replace("1.2.40", "1.2.45"), PLUGIN.replace("1.2.40", "1.2.45"));
    land(&b, &[("src/a.rs", "a"), ("Cargo.toml", &c), ("herdr-plugin.toml", &p)], "Release 1.2.45");
    let (code, said, asked) = run(&b);
    assert!(code == 0 && at(&b, "v1.2.45") == at(&b, "main") && asked.contains("release.yml --ref v1.2.45"), "{said} {asked}");
    assert_eq!(subject(&b, "main"), "Release 1.2.45");
    // one below the newest tag is raised from that tag
    let b = bench(CARGO, PLUGIN, PACKAGE, &["v1.2.40", "v1.2.43"]);
    let (c, p) = (CARGO.replace("1.2.40", "1.2.41"), PLUGIN.replace("1.2.40", "1.2.41"));
    land(&b, &[("src/a.rs", "a"), ("Cargo.toml", &c), ("herdr-plugin.toml", &p)], "Release 1.2.41");
    let (code, said, _) = run(&b);
    assert!(code == 0 && !has(&b, "v1.2.41") && on(&b, "v1.2.44", "herdr-plugin.toml").contains("version = \"1.2.44\""), "{said}");
    // the newest tag made off main: no tag, and the run says why
    let b = bench(CARGO, PLUGIN, PACKAGE, &["v1.2.40"]);
    let side = b.join("side");
    git(&b, &["clone", "-q", "origin.git", side.to_str().unwrap()]);
    write(&side.join("src/c.rs"), "c");
    git(&side, &["add", "-A"]);
    git(&side, &["commit", "-q", "-m", "c"]);
    write(&side.join("src/d.rs"), "d");
    git(&side, &["add", "-A"]);
    git(&side, &["commit", "-q", "-m", "d"]);
    git(&side, &["push", "-q", "origin", "HEAD:refs/tags/v1.2.50"]);
    let (code, said, asked) = run(&b);
    assert!(code == 1 && said.contains("v1.2.50 is made neither on main") && !asked.contains("workflow run"), "{said}");
}
