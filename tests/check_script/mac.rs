//! [real programs] On a Mac, outside CI: the whole suite is refused (its one run is in CI), unless
//! `SUITE_COMPLETE_MAC=1` says otherwise; picked tests run two processes at once, without the lock; `--since` whose
//! pick is everything runs the tests beside the code and says the rest is in CI. CI, Linux, a machine without `lockf` and
//! `HERDR_PROJECTS_TEST_PROCS` are as they were. The suites, `uname` and `lockf` are stand-ins, the lock a file of its own.
use crate::check_script::Bench;

const REFUSED: &str = "The whole suite does not run on this Mac. Run npm run check <names>, or npm run check -- --since <commit>, then push: the whole suite runs in CI, on the VM.\n";
const PASS: (&str, &str) = ("SUITE_COMPLETE_MAC", "1");
const SAID: &str = "SUITE_COMPLETE_MAC=1: the whole suite runs on this Mac.";
const REST: &str = "the rest of the suite runs in CI";

/// What a run did: its exit code, what it printed, how often it took the lock, its test processes (of the test program
/// `main`, and all), the most at once, and the tests it ran.
struct Did { code: i32, out: String, err: String, locks: usize, main: usize, all: usize, at_once: usize, ran: Vec<String> }

/// A repo with the scripts and a first commit, on a Mac of three cores with a `lockf`, whose test programs (`main` of
/// twenty tests, one of the code's own of twenty) write down when each of their processes starts and ends.
fn bench(name: &str) -> (Bench, String) {
    let b = Bench::new(&format!("mac-{name}"));
    let d = b.base.display().to_string();
    b.stub("uname", "echo Darwin");
    b.stub("xcrun", "exit 1");
    b.stub("lockf", &format!("echo lock >> '{d}/locks'"));
    for (bin, test) in [("main-0", "sync::t"), ("sw_core-0", "clock::t")] {
        b.stub(bin, &format!("if [ \"$1\" = --list ]; then i=0; while [ $i -lt 20 ]; do echo \"{test}$i: test\"; i=$((i + 1)); done; exit 0; fi\nfor t in \"$@\"; do case $t in -*) ;; *) echo $t >> '{d}/ran' ;; esac; done\necho 'start {bin}' >> '{d}/procs'; i=0; while [ $i -lt 200 ] && [ $(grep -c start '{d}/procs') -lt 2 ]; do i=$((i + 1)); sleep 0.05; done; sleep 0.2; echo 'end {bin}' >> '{d}/procs'\necho 'test result: ok. 1 passed; 0 failed;'"));
    }
    let built: Vec<String> = ["main-0", "sw_core-0"].iter().map(|p| format!("echo '{{\"profile\":{{\"test\":true}},\"executable\":\"{d}/bin/{p}\"}}'")).collect();
    b.stub("cargo", &format!("case \"$*\" in *--no-run*) {} ;; *--doc*) echo 'test result: ok. 0 passed;' ;; esac", built.join("; ")));
    let proj = b.base.join("proj");
    for (f, text) in [("tests/main.rs", "x"), ("tests/sync.rs", "x"), ("tests/guard.rs", "x"), ("Cargo.toml", "x"), (".gitignore", "target\n")] {
        std::fs::create_dir_all(proj.join(f).parent().unwrap()).unwrap();
        std::fs::write(proj.join(f), text).unwrap();
    }
    std::fs::create_dir_all(proj.join("target/quick")).unwrap();
    std::fs::copy(b.base.join("bin/rustc"), proj.join("target/quick/herdr-projects")).unwrap();
    b.git(&["add", "-A"]); b.git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "first"]);
    let first = std::process::Command::new("git").args(["rev-parse", "HEAD"]).current_dir(&proj).output().unwrap();
    (b, String::from_utf8_lossy(&first.stdout).trim().to_string())
}
fn run(b: &Bench, args: &[&str], env: &[(&str, &str)]) -> Did {
    let at = |f: &str| b.base.join(f);
    for f in ["locks", "procs", "ran"] { let _ = std::fs::remove_file(at(f)); }
    let (code, out, err) = b.run(args, env);
    let read = |f: &str| std::fs::read_to_string(at(f)).unwrap_or_default().lines().map(String::from).collect::<Vec<_>>();
    let (procs, mut now, mut most) = (read("procs"), 0usize, 0);
    for l in &procs { if l.starts_with("start") { now += 1; most = most.max(now); } else { now -= 1; } }
    let started = |w: &str| procs.iter().filter(|l| l.starts_with("start") && l.contains(w)).count();
    Did { code, out, err, locks: read("locks").len(), main: started("main-0"), all: started(""), at_once: most, ran: read("ran") }
}
fn change(b: &Bench, f: &str, text: &str) { std::fs::write(b.base.join("proj").join(f), text).unwrap(); }
fn since(first: &str) -> Vec<&str> { vec!["scripts/check.sh", "--since", first] }

#[test]
fn real_programs_on_a_mac_the_whole_suite_is_refused_with_what_to_do_and_runs_nothing() {
    let (b, _) = bench("refused");
    for args in [&["scripts/check.sh"][..], &["scripts/check.sh", "--all"], &["scripts/check.sh", "--fresh"], &["scripts/run-tests.sh"]] {
        for env in [&[][..], &[("SUITE_COMPLETE_MAC", "0")], &[("SUITE_COMPLETE_TENUE", "1")], &[("HERDR_PROJECTS_TEST_PROCS", "8")]] {
            let d = run(&b, args, env);
            assert_eq!((d.code, d.err.as_str(), d.all, d.locks), (2, REFUSED, 0, 0), "{args:?} {env:?} {}", d.out);
        }
    }
    // a name of only blanks picks nothing: not a way round
    let d = run(&b, &["scripts/check.sh", " "], &[]);
    assert_eq!((d.code, d.all), (2, 0), "{}", d.err); assert!(d.err.starts_with(REFUSED), "{}", d.err);
}

#[test]
fn real_programs_on_a_mac_the_whole_suite_runs_with_the_pass_said_once_each_time_under_the_lock_in_eight_processes() {
    let (b, first) = bench("pass");
    change(&b, "Cargo.toml", "changed");
    for args in [&["scripts/check.sh", "--all"][..], &["scripts/check.sh", "--fresh"], &["scripts/run-tests.sh"], &["scripts/check.sh", "--fresh", "--since", &first]] {
        let d = run(&b, args, &[PASS]);
        assert_eq!((d.code, d.main, d.locks), (0, 8, 1), "{args:?} {}", d.err);
        assert_eq!(d.out.matches(SAID).count(), 1, "{args:?} {}", d.out);
    }
    let d = run(&b, &["scripts/run-tests.sh"], &[PASS, ("HERDR_PROJECTS_TEST_PROCS", "3")]);
    assert_eq!((d.code, d.main), (0, 3), "your own number");
}

#[test]
fn real_programs_on_a_mac_picked_tests_run_two_processes_at_once_without_the_lock() {
    let (b, _) = bench("names");
    for args in [&["scripts/check.sh", "--fresh", "sync"][..], &["scripts/check.sh", "--fresh", "guard", "sync"], &["scripts/run-tests.sh", "=sync"], &["scripts/run-tests.sh", "--units", "=sync"], &["scripts/run-tests.sh", "--units"], &["scripts/run-tests.sh", "word"]] {
        let d = run(&b, args, &[]);
        assert_eq!((d.code, d.at_once, d.locks), (0, 2, 0), "{args:?} {}", d.err);
        assert!(!d.out.contains("SUITE_COMPLETE_MAC"), "{}", d.out);
        assert!(d.main == 2 || (d.main == 0 && d.all == 2), "{args:?} {}", d.main);
        let mut once = d.ran.clone(); once.sort(); once.dedup();
        assert_eq!((once.len(), d.ran.len()), (if d.main == 2 && d.all == 4 { 40 } else { 20 }, once.len()), "each test once: {args:?}");
    }
    let d = run(&b, &["scripts/check.sh", "--fresh", "sync"], &[("HERDR_PROJECTS_TEST_PROCS", "5")]);
    assert_eq!((d.code, d.main, d.locks), (0, 5, 0), "your own number");
}

#[test]
fn real_programs_on_a_mac_a_partial_since_takes_no_lock_and_one_of_everything_runs_the_tests_beside_the_code() {
    let (b, first) = bench("since");
    change(&b, "tests/sync.rs", "changed");
    for env in [&[][..], &[PASS]] {
        let d = run(&b, &since(&first), env);
        assert_eq!((d.code, d.main, d.at_once, d.locks), (0, 2, 2, 0), "{env:?} {}", d.err);
        assert!(!d.out.contains(REST) && !d.out.contains(SAID), "{}", d.out);
    }
    // everything: by what changed, by a commit that is not there, by none given (the board's first round)
    change(&b, "Cargo.toml", "changed");
    for args in [since(&first), since("nope"), vec!["scripts/check.sh", "--since"], vec!["scripts/check.sh", "--since="]] {
        let d = run(&b, &args, &[]);
        assert_eq!((d.code, d.main, d.all, d.locks), (0, 0, 2, 0), "{args:?} {}", d.err);
        assert_eq!(d.out.matches(REST).count(), 1, "{args:?} {}", d.out);
        // remembered as that, and never as the whole check
        let again = run(&b, &args, &[]);
        assert_eq!((again.code, again.all), (0, 0)); assert!(again.out.contains("already passed"), "{}", again.out);
        // with the pass it is the whole suite, not known from it
        let d = run(&b, &["scripts/check.sh", "--fresh", args[1], args.get(2).unwrap_or(&"")][..if args.len() > 2 { 4 } else { 3 }], &[PASS]);
        assert_eq!((d.code, d.main, d.locks), (0, 8, 1), "{args:?} {}", d.err);
        let _ = std::fs::remove_dir_all(b.home().join(".cache/herdr-projects-check"));
    }
    let d = run(&b, &since(&first), &[]);
    assert_eq!((d.code, d.all), (0, 2), "{}", d.err);
    let d = run(&b, &since(&first), &[PASS]);
    assert_eq!((d.code, d.main), (0, 8), "known from the reduced run: {}", d.out);
}

#[test]
fn real_programs_the_code_checked_under_the_lock_is_the_code_of_its_turn() {
    let (b, first) = bench("turn");
    change(&b, "Cargo.toml", "changed");
    // while it waits for its turn the code becomes a change that reaches one file
    b.stub("lockf", &format!("cd '{}' && printf x > Cargo.toml && echo changed > tests/sync.rs; echo lock >> '{}/locks'", b.base.join("proj").display(), b.base.display()));
    let d = run(&b, &since(&first), &[PASS]);
    assert_eq!((d.code, d.main, d.at_once, d.locks), (0, 2, 2, 1), "{}", d.err);
    assert!(d.out.contains("The shorter check: the test files"), "{}", d.out);
}

#[test]
fn real_programs_a_since_that_comes_to_pick_everything_while_it_builds_starts_over_under_the_lock() {
    let (b, first) = bench("grows");
    change(&b, "tests/sync.rs", "changed");
    // the build changes what the pick depends on; every step writes down whether the lock was taken by then
    let d = b.base.display().to_string();
    let cargo = std::fs::read_to_string(b.base.join("bin/cargo")).unwrap().replacen("#!/bin/sh\n", "", 1);
    b.stub("cargo", &format!("case \"$1\" in build) echo changed > '{}'; ls '{d}/locks' >/dev/null 2>&1 && echo under >> '{d}/builds' || echo without >> '{d}/builds' ;; esac\n{cargo}", b.base.join("proj/Cargo.toml").display()));
    let d = run(&b, &since(&first), &[PASS]);
    assert_eq!((d.code, d.main, d.locks), (0, 8, 1), "{} {}", d.out, d.err);
    assert_eq!(std::fs::read_to_string(b.base.join("builds")).unwrap(), "without\nunder\n", "built again in its turn");
    assert_eq!(d.out.matches(SAID).count(), 1, "{}", d.out);
    assert_eq!(std::fs::read_dir(b.home().join(".cache/herdr-projects/running")).unwrap().count(), 0, "it took itself off");
}

#[test]
fn real_programs_ci_linux_and_a_mac_without_lockf_are_as_they_were() {
    let (b, first) = bench("same");
    change(&b, "Cargo.toml", "changed");
    // a PATH with everything but lockf
    let tools = b.base.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    for d in ["/bin", "/usr/bin"] {
        for e in std::fs::read_dir(d).unwrap().flatten().filter(|e| e.file_name() != "lockf") { let _ = std::os::unix::fs::symlink(e.path(), tools.join(e.file_name())); }
    }
    let bare = format!("{}:{}", b.base.join("bin").display(), tools.display());
    for (what, system, env) in [("CI", "Darwin", ("CI", "true")), ("Linux", "Linux", ("X", "")), ("no lockf", "Darwin", ("PATH", bare.as_str()))] {
        b.stub("uname", &format!("echo {system}"));
        if what == "no lockf" { std::fs::remove_file(b.base.join("bin/lockf")).unwrap(); }
        // three cores: six processes a test program, whatever is picked; everything runs, nothing is refused or said
        for (args, main) in [(vec!["scripts/check.sh", "--fresh"], 6), (vec!["scripts/check.sh", "--fresh", "sync"], 6), (vec!["scripts/run-tests.sh"], 6), (vec!["scripts/run-tests.sh", "--units"], 0), (vec!["scripts/check.sh", "--fresh", "--since", &first], 6)] {
            let d = run(&b, &args, &[env]);
            assert_eq!((d.code, d.main), (0, main), "{what} {args:?} {}", d.err);
            assert!(!d.out.contains(REST) && !d.out.contains(SAID), "{what} {}", d.out);
        }
        let d = run(&b, &["scripts/run-tests.sh"], &[env, ("HERDR_PROJECTS_TEST_PROCS", "4")]);
        assert_eq!(d.main, 4, "{what}");
    }
}
