//! [real programs] release.yml's own macOS steps, taken from the workflow's text and run with bash as GitHub does, with
//! a fake `gh` whose release is a folder: each target attaches its file by itself, the other one cancelled or not; a run
//! again builds and attaches only what is missing and never writes over a file that is there; the binary is never on
//! the release without its `.sha256`, looked at after each change; a dry run attaches nothing.
use super::install_release::read;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
const ARM: &str = "herdr-projects-macos-aarch64";
const INTEL: &str = "herdr-projects-macos-x86_64";

/// The release is the folder `rel` (none: not made yet; `rel/.draft`: not published yet). Each change is a line in
/// `changes`, `ALONE` added when it leaves a binary with no checksum. `create-late`: another job makes the release
/// first. `upload-fails`: uploading a binary fails, leaving a broken one. `upload-lost`: it is stored, its answer lost.
/// `upload-refused`: nothing is stored. `delete-fails`: a binary cannot be taken off. `down`: GitHub does not answer.
const GH: &str = r#"#!/bin/bash
B='@B@'; R="$B/rel"; verb=$2; shift 3
[ -e "$B/down" ] && exit 1
q=""; prev=""; files=()
for a in "$@"; do
  [ "$prev" = -q ] && q=$a
  case "$a" in herdr-projects-*) files+=("$a") ;; esac
  prev=$a
done
changed() {
  local f alone=""
  for f in "$R"/herdr-projects-*; do case "$f" in *.sha256|*.broken|*'*') ;; *) [ -e "$f.sha256" ] || alone=" ALONE" ;; esac; done
  echo "$verb ${files[*]}$alone" >> "$B/changes"
}
case "$verb" in
  view) [ -d "$R" ] || { echo "release not found" >&2; exit 1; }
    draft=false; [ -e "$R/.draft" ] && draft=true
    ls "$R" | jq -Rn --argjson d $draft '{isDraft: $d, assets: [inputs | {name: sub("[.]broken$"; ""), state: (if endswith(".broken") then "starter" else "uploaded" end)}]}' | jq -r "$q" ;;
  create) [ -e "$B/create-late" ] && mkdir -p "$R"
    if [ -d "$R" ] && [ ! -e "$R/.draft" ]; then echo "already exists" >&2; exit 1; fi
    mkdir -p "$R"; rm -f "${R:?}/.draft"; cp "${files[@]}" "$R/"; changed ;;
  delete-asset) f=${files[0]}
    [ -e "$R/$f" ] || [ -e "$R/$f.broken" ] || exit 1
    case "$f" in *.sha256) ;; *) [ -e "$B/delete-fails" ] && exit 1 ;; esac
    rm -f "${R:?}/${f:?}" "${R:?}/${f:?}.broken"; changed ;;
  upload) f=${files[0]}
    case "$f" in *.sha256) ;; *) [ -e "$B/upload-fails" ] && { touch "$R/$f.broken"; exit 1; }; [ -e "$B/upload-refused" ] && exit 1 ;; esac
    rm -f "${R:?}/${f:?}.broken"; cp "$f" "$R/$f"; changed
    case "$f" in *.sha256) ;; *) [ ! -e "$B/upload-lost" ] || exit 1 ;; esac ;;
  *) exit 1 ;;
esac
"#;

/// The `run: |` block of the step named `name`, as GitHub hands it to bash.
fn step(name: &str) -> String {
    let t = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/release.yml"));
    let from = &t[t.find(&format!("- name: {name}")).unwrap_or_else(|| panic!("no step {name}"))..];
    let run = &from[from.find("        run: |\n").unwrap() + "        run: |\n".len()..];
    run.lines().take_while(|l| l.is_empty() || l.starts_with("          ")).map(|l| format!("{}\n", l.get(10..).unwrap_or(""))).collect()
}
struct World { base: PathBuf }
impl World {
    /// No release yet.
    fn new() -> World {
        let base = std::env::temp_dir().join(format!("sw-release-macos-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("bin")).unwrap();
        let gh = base.join("bin/gh");
        std::fs::write(&gh, GH.replace("@B@", &base.display().to_string())).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        World { base }
    }
    /// A published release holding `files`, each with the text `old`.
    fn with(files: &[&str]) -> World {
        let w = World::new();
        std::fs::create_dir_all(w.base.join("rel")).unwrap();
        for f in files { w.put(f, "old"); }
        w
    }
    fn put(&self, f: &str, text: &str) { std::fs::write(self.base.join("rel").join(f), text).unwrap(); }
    fn flag(&self, f: &str) { std::fs::write(self.base.join(f), "").unwrap(); }
    fn bash(&self, script: &str, dir: &Path, env: &[(&str, &str)]) -> (bool, String) {
        let _one = crate::common::one_at_a_time(); // other tests change PATH
        let path = format!("{}:{}", self.base.join("bin").display(), std::env::var("PATH").unwrap_or_default());
        let o = Command::new("bash").args(["--noprofile", "--norc", "-eo", "pipefail", "-c", script]).current_dir(dir)
            .env("PATH", path).env("TAG", "v1.2.73").env("GITHUB_OUTPUT", self.base.join("output")).envs(env.iter().copied()).output().unwrap();
        (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
    }
    /// The files a run would build.
    fn missing(&self, dry: &str) -> Vec<String> {
        let _ = std::fs::remove_file(self.base.join("output"));
        let (ok, said) = self.bash(&step("Find the macOS files the release lacks"), &self.base, &[("DRY_RUN", dry)]);
        assert!(ok, "{said}");
        let v: Value = serde_json::from_str(read(&self.base.join("output")).strip_prefix("targets=").unwrap()).unwrap();
        v.as_array().unwrap().iter().map(|t| {
            assert!(t["target"].is_string() && t["runs"].is_string(), "{t}");
            t["file"].as_str().unwrap().to_string()
        }).collect()
    }
    /// The step that ends the job of `file`'s target, its build having succeeded.
    fn attach(&self, file: &str, dry: &str) -> (bool, String) {
        let dist = self.base.join(format!("dist-{file}"));
        std::fs::create_dir_all(&dist).unwrap();
        std::fs::write(dist.join(file), "new").unwrap();
        std::fs::write(dist.join(sum(file)), format!("{}  {file}\n", sw::install::sha256(&dist.join(file)).unwrap())).unwrap();
        self.bash(&step("Attach the file and its checksum"), &dist, &[("FILE", file), ("DRY_RUN", dry)])
    }
    fn on_release(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.base.join("rel")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
    fn text(&self, f: &str) -> String { read(&self.base.join("rel").join(f)) }
    /// What was changed on the release, never leaving a binary without its checksum.
    fn changes(&self) -> String {
        let c = read(&self.base.join("changes"));
        assert!(!c.contains("ALONE"), "{c}");
        c
    }
}
fn sum(f: &str) -> String { format!("{f}.sha256") }

#[test]
fn real_programs_a_cancelled_target_does_not_hold_back_the_other_and_a_run_again_adds_only_it() {
    // v1.2.73: the Linux files there, aarch64 built, x86_64 cancelled (its job never ran a step)
    let linux = "herdr-projects-linux-x86_64";
    let w = World::with(&[linux, &sum(linux)]);
    assert_eq!(w.missing("false"), [INTEL, ARM]);
    let (ok, said) = w.attach(ARM, "false");
    assert!(ok, "{said}");
    assert_eq!(w.on_release(), [linux.to_string(), sum(linux), ARM.into(), sum(ARM)]);
    assert_eq!(w.changes(), format!("upload {}\nupload {ARM}\n", sum(ARM)));
    // the run again: only the one missing, then nothing
    w.put(ARM, "published");
    assert_eq!(w.missing("false"), [INTEL]);
    assert!(w.attach(INTEL, "false").0);
    assert_eq!(w.text(ARM), "published", "never written over");
    assert!(w.missing("false").is_empty());
    assert_eq!(w.changes().lines().count(), 4);
}

#[test]
fn real_programs_a_target_already_published_is_left_as_it_is() {
    let w = World::with(&[ARM, &sum(ARM)]);
    let (ok, said) = w.attach(ARM, "false"); // another run attached it meanwhile
    assert!(ok && said.contains("is there already"), "{said}");
    assert_eq!((w.text(ARM), w.changes()), ("old".into(), String::new()));
}

#[test]
fn real_programs_the_release_is_made_with_the_pair_or_added_to_when_another_job_makes_it_first() {
    let made = format!("create {ARM} {}\n", sum(ARM));
    let w = World::new();
    assert_eq!(w.missing("false"), [INTEL, ARM]);
    assert!(w.attach(ARM, "false").0);
    assert_eq!(w.changes(), made);
    let w = World::new();
    w.flag("create-late");
    let (ok, said) = w.attach(ARM, "false");
    assert!(ok, "{said}");
    assert_eq!((w.on_release(), w.changes().contains("create")), (vec![ARM.to_string(), sum(ARM)], false));
    // another job's draft, not published yet, is not the release
    let w = World::with(&[".draft"]);
    assert!(w.attach(ARM, "false").0);
    assert_eq!(w.changes(), made);
}

#[test]
fn real_programs_half_a_pair_counts_as_missing_and_is_replaced_by_the_new_pair() {
    for half in [ARM.to_string(), sum(ARM)] {
        let w = World::with(&[&half, INTEL, &sum(INTEL)]);
        assert_eq!(w.missing("false"), [ARM], "{half}");
        let (ok, said) = w.attach(ARM, "false");
        assert!(ok, "{said}");
        assert!(w.text(ARM) == "new" && w.text(&sum(ARM)).ends_with(&format!("  {ARM}\n")), "{half}");
        w.changes();
    }
}

#[test]
fn real_programs_a_failed_upload_leaves_neither_file_and_fails_the_job() {
    let w = World::with(&[]);
    w.flag("upload-fails");
    assert!(!w.attach(ARM, "false").0);
    assert!(w.on_release().is_empty(), "{:?}", w.on_release());
    std::fs::remove_file(w.base.join("upload-fails")).unwrap();
    // a broken upload left there (the job was killed in the middle of it) counts as missing
    w.put(&format!("{ARM}.broken"), "");
    w.put(&sum(ARM), "old");
    assert_eq!(w.missing("false"), [INTEL, ARM]);
    assert!(w.attach(ARM, "false").0);
    assert_eq!(w.on_release(), [ARM.to_string(), sum(ARM)]);
    w.changes();
}

#[test]
fn real_programs_a_failed_upload_keeps_the_checksum_while_the_binary_may_be_there() {
    // stored, the answer lost, and it cannot be taken off: both stay, a whole pair the run again leaves as it is
    let w = World::with(&[]);
    w.flag("upload-lost");
    w.flag("delete-fails");
    let (ok, said) = w.attach(ARM, "false");
    assert!(!ok, "{said}\n{}", w.changes());
    assert_eq!(w.on_release(), [ARM.to_string(), sum(ARM)]);
    w.changes();
    assert_eq!(w.missing("false"), [INTEL]);
    // a broken binary that cannot be taken off either: its checksum stays, and the pair still counts as missing
    let w = World::with(&[]);
    w.flag("upload-fails");
    w.flag("delete-fails");
    assert!(!w.attach(ARM, "false").0);
    assert_eq!(w.on_release(), [format!("{ARM}.broken"), sum(ARM)]);
    assert_eq!(w.missing("false"), [INTEL, ARM]);
    // stored, the answer lost, and taken off: neither stays
    let w = World::with(&[]);
    w.flag("upload-lost");
    assert!(!w.attach(ARM, "false").0);
    assert!(w.on_release().is_empty(), "{:?}", w.on_release());
    w.changes();
    // nothing was stored: there is no binary to take off, and its checksum goes
    let w = World::with(&[]);
    w.flag("upload-refused");
    assert!(!w.attach(ARM, "false").0);
    assert!(w.on_release().is_empty(), "{:?}", w.on_release());
}

#[test]
fn real_programs_a_dry_run_builds_both_and_attaches_nothing_and_no_answer_fails() {
    let w = World::with(&[ARM, &sum(ARM)]);
    assert_eq!(w.missing("true"), [INTEL, ARM]);
    for f in [INTEL, ARM] { assert!(w.attach(f, "true").0); }
    assert_eq!((w.on_release(), w.changes()), (vec![ARM.to_string(), sum(ARM)], String::new()));
    w.flag("down");
    assert_eq!(w.missing("false"), [INTEL, ARM]);
    assert!(!w.attach(INTEL, "false").0, "GitHub does not answer: the job fails");
}
