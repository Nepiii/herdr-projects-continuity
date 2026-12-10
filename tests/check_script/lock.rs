//! [real programs] One whole suite at a time on a Mac (`scripts/suite-lock.sh`): two started together never overlap, a
//! holder that was killed or left a server behind lets the next one start, and where there is no lock to take (CI, no
//! `lockf`, a file that cannot be opened, a suite inside a suite, tests picked by name) nothing waits. The suites are
//! stand-ins and the lock a file of the test's own; where there is no `lockf` (Linux) only what needs none is looked at.
use crate::check_script::Bench;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const ALL: &[&str] = &["sh", "scripts/check.sh", "--all"];
const SINCE: &[&str] = &["sh", "scripts/check.sh", "--since", "abc"];
const TESTS: &[&str] = &["sh", "scripts/run-tests.sh"];
const NAMED: &[&str] = &["sh", "scripts/check.sh", "textbox"];
const NAMED_TESTS: &[&str] = &["sh", "scripts/run-tests.sh", "textbox"];
fn has_lockf() -> bool { std::path::Path::new("/usr/bin/lockf").exists() }

/// A bench whose suite is a stand-in cargo: it writes down when it started, does `body`, writes down when it ended and
/// stops the suite with exit 7.
fn bench(name: &str, body: &str) -> Bench {
    let b = Bench::new(&format!("lock-{name}"));
    let d = b.base.display();
    b.stub("cargo", &format!("now() {{ perl -MTime::HiRes -e 'print Time::HiRes::time()'; }}\necho \"start $(now)\" >> '{d}/log'\n{body}\necho \"end $(now)\" >> '{d}/log'\nexit 7"));
    b
}
fn log(b: &Bench) -> Vec<String> { std::fs::read_to_string(b.base.join("log")).unwrap_or_default().lines().map(String::from).collect() }
fn starts(b: &Bench) -> usize { log(b).iter().filter(|l| l.starts_with("start")).count() }
fn until(what: &str, f: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !f() { assert!(Instant::now() < end, "never came: {what}"); std::thread::sleep(Duration::from_millis(20)); }
}
/// A suite started now, its stderr in a file of its own.
struct Run { child: Child, err: PathBuf }
impl Run {
    fn says(&self) -> String { std::fs::read_to_string(&self.err).unwrap_or_default() }
    fn code(&mut self) -> Option<i32> {
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            if let Some(s) = self.child.try_wait().unwrap() { return s.code(); }
            assert!(Instant::now() < end, "still runs: {}", self.says());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
impl Drop for Run { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
fn start(b: &Bench, n: &str, cmd: &[&str], env: &[(&str, &str)]) -> Run {
    let err = b.base.join(format!("err-{n}"));
    let child = Command::new(cmd[0]).args(&cmd[1..]).current_dir(b.base.join("proj")).env_clear().env("HOME", b.home())
        .env("PATH", format!("{}:/usr/bin:/bin", b.base.join("bin").display())).envs(env.iter().copied())
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(std::fs::File::create(&err).unwrap()).spawn().unwrap();
    Run { child, err }
}
/// Holds the suite until `go` is made (or the test ended and took its folder along).
fn gate(b: &str) -> String { format!("while [ -d '{b}' ] && [ ! -e '{b}/go' ]; do sleep 0.05; done") }
fn held(name: &str) -> Bench {
    let at = std::env::temp_dir().join(format!("sw-check-script-{}-lock-{name}", std::process::id()));
    bench(name, &gate(&at.display().to_string()))
}
fn go(b: &Bench) { std::fs::write(b.base.join("go"), "").unwrap(); }
/// The suites ran one after the other: each start follows the end before it, by the log's order and by its times.
fn one_at_a_time(b: &Bench, n: usize) {
    let l = log(b);
    let kinds: Vec<&str> = l.iter().map(|x| x.split(' ').next().unwrap()).collect();
    assert_eq!(kinds, ["start", "end"].repeat(n), "{l:?}");
    let t: Vec<f64> = l.iter().map(|x| x.split(' ').nth(1).unwrap().parse().unwrap()).collect();
    assert!(t.windows(2).all(|w| w[0] <= w[1]), "{l:?}");
}

#[test]
fn real_programs_two_whole_suites_started_together_never_overlap_and_each_gives_its_own_exit_code() {
    if !has_lockf() { return; }
    for (i, (one, two)) in [(ALL, ALL), (ALL, SINCE), (SINCE, TESTS), (TESTS, ALL)].into_iter().enumerate() {
        let b = held(&format!("two{i}"));
        let mut a = start(&b, "a", one, &[]);
        until("the first suite's start", || starts(&b) == 1);
        let progress = b.base.join("progress");
        let mut c = start(&b, "c", two, &[("HERDR_PROJECTS_PROGRESS", progress.to_str().unwrap())]);
        until("the line that says it waits", || c.says().contains("waits its turn") || starts(&b) > 1);
        assert!(!c.says().contains("starts now") && starts(&b) == 1, "{one:?} {two:?}: {} {:?}", c.says(), log(&b));
        assert!(std::fs::read_to_string(&progress).unwrap().contains("waiting"));
        go(&b);
        assert_eq!((a.code(), c.code()), (Some(7), Some(7)), "{} {}", a.says(), c.says());
        one_at_a_time(&b, 2);
        assert!(!a.says().contains("waits its turn"), "{}", a.says());
        let s = c.says();
        assert!(s.find("waits its turn").unwrap() < s.find("starts now").unwrap(), "{s}");
        assert!(s.matches("The check stopped while").count() <= 1, "{s}");
    }
    // at the very same moment, several
    let b = bench("same", "sleep 0.2");
    let mut all: Vec<Run> = (0..4).map(|i| start(&b, &i.to_string(), if i % 2 == 0 { ALL } else { SINCE }, &[])).collect();
    for r in &mut all { assert_eq!(r.code(), Some(7)); }
    one_at_a_time(&b, 4);
}

#[test]
fn real_programs_a_check_that_waited_looks_again_whether_this_code_passed_meanwhile() {
    if !has_lockf() { return; }
    let at = std::env::temp_dir().join(format!("sw-check-script-{}-lock-again", std::process::id()));
    let b = bench("again", &format!("{}\nexit 0", gate(&at.display().to_string())));
    let proj = b.base.join("proj");
    std::fs::create_dir_all(proj.join("target/quick")).unwrap();
    std::fs::copy(b.base.join("bin/rustc"), proj.join("target/quick/herdr-projects")).unwrap();
    std::fs::write(proj.join(".gitignore"), "target\n").unwrap();
    std::fs::write(proj.join("scripts/run-tests.sh"), "exit 0\n").unwrap();
    b.git(&["add", "-A"]); // an index to copy: without one the code's stamp is not known
    let mut a = start(&b, "a", ALL, &[]);
    until("the first suite's start", || starts(&b) == 1);
    let mut c = start(&b, "c", ALL, &[]);
    until("the line that says it waits", || c.says().contains("waits its turn"));
    go(&b);
    assert_eq!((a.code(), c.code()), (Some(0), Some(0)), "{} {}", a.says(), c.says());
    assert_eq!(starts(&b), 1, "the second answered from what the first passed");
    // known: no turn to wait for
    let mut holder = start(&b, "h", &["lockf", "-k", b.base.join("suite.lock").to_str().unwrap(), "sh", "-c", "echo held >&2; exec sleep 60"], &[]);
    until("the holder", || holder.says().contains("held"));
    let mut k = start(&b, "k", ALL, &[]);
    assert_eq!((k.code(), k.says().as_str()), (Some(0), ""));
    assert!(holder.child.try_wait().unwrap().is_none());
}

#[test]
fn real_programs_after_a_holder_killed_by_kill_9_the_next_suite_starts() {
    if !has_lockf() { return; }
    for (n, cmd) in [("all", ALL), ("tests", TESTS)] {
        let b = held(&format!("killed-{n}"));
        let mut a = start(&b, "a", cmd, &[]);
        until("the first suite's start", || starts(&b) == 1);
        let c = start(&b, "c", ALL, &[]);
        until("the line that says it waits", || c.says().contains("waits its turn"));
        a.child.kill().unwrap(); // SIGKILL
        a.child.wait().unwrap();
        until("the next suite's start", || starts(&b) == 2);
        assert!(c.says().contains("starts now"), "{}", c.says());
        go(&b); // lets what the killed one left end
        until("both ended", || log(&b).iter().filter(|l| l.starts_with("end")).count() == 2);
    }
}

#[test]
fn real_programs_a_server_the_suite_left_behind_does_not_keep_the_lock() {
    if !has_lockf() { return; }
    for (n, cmd) in [("all", ALL), ("tests", TESTS)] {
        let at = std::env::temp_dir().join(format!("sw-check-script-{}-lock-server-{n}", std::process::id()));
        let b = bench(&format!("server-{n}"), &format!("sleep 60 </dev/null >/dev/null 2>&1 &\necho $! >> '{}/server'", at.display()));
        assert_eq!(start(&b, "a", cmd, &[]).code(), Some(7));
        let mut c = start(&b, "c", cmd, &[]);
        let code = c.code();
        let pids: Vec<i32> = std::fs::read_to_string(b.base.join("server")).unwrap().lines().map(|l| l.parse().unwrap()).collect();
        let alive = unsafe { libc::kill(pids[0], 0) } == 0;
        for p in &pids { unsafe { libc::kill(*p, libc::SIGKILL); } }
        assert!(alive, "the server still ran when the next suite did");
        assert_eq!(code, Some(7));
        assert!(!c.says().contains("waits its turn"), "{}", c.says());
        one_at_a_time(&b, 2);
    }
}

#[test]
fn real_programs_tests_by_name_a_suite_in_a_suite_ci_and_a_machine_without_lockf_take_no_lock() {
    let b = bench("none", "true");
    // a PATH with everything but lockf
    let tools = b.base.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    for d in ["/bin", "/usr/bin"] {
        for e in std::fs::read_dir(d).unwrap().flatten().filter(|e| e.file_name() != "lockf") { let _ = std::os::unix::fs::symlink(e.path(), tools.join(e.file_name())); }
    }
    let bare = format!("{}:{}", b.base.join("bin").display(), tools.display());
    let mut holder = has_lockf().then(|| start(&b, "h", &["lockf", "-k", b.base.join("suite.lock").to_str().unwrap(), "sh", "-c", "echo held >&2; exec sleep 60"], &[]));
    if let Some(h) = &holder { until("the holder", || h.says().contains("held")); }
    let cases: [(&[&str], &[(&str, &str)]); 8] = [
        (NAMED, &[]), (NAMED_TESTS, &[]), (ALL, &[("SUITE_COMPLETE_TENUE", "1")]), (TESTS, &[("SUITE_COMPLETE_TENUE", "1")]),
        (ALL, &[("CI", "true")]), (SINCE, &[("CI", "1")]), (ALL, &[("PATH", &bare)]), (TESTS, &[("PATH", &bare)]),
    ];
    for (i, (cmd, env)) in cases.into_iter().enumerate() {
        let mut r = start(&b, &format!("n{i}"), cmd, env);
        assert_eq!(r.code(), Some(7), "{cmd:?} {env:?}: {}", r.says());
        assert!(!r.says().contains("suite"), "{cmd:?} {env:?}: {}", r.says());
        assert_eq!(starts(&b), i + 1);
    }
    if let Some(h) = &mut holder { assert!(h.child.try_wait().unwrap().is_none(), "the lock was held all along"); }
}

#[test]
fn real_programs_a_suite_in_a_suite_waits_for_nothing_in_another_time_zone_or_with_the_lock_script_replaced() {
    if !has_lockf() { return; }
    // as it is, and with the script put anew while the suite runs: the same words in another file, as `git restore` does
    for (i, before) in ["", "cp scripts/suite-lock.sh scripts/new.sh; mv scripts/new.sh scripts/suite-lock.sh;"].into_iter().enumerate() {
        let at = std::env::temp_dir().join(format!("sw-check-script-{}-lock-nested{i}", std::process::id()));
        // the suite runs whole suites itself, once, and waits for them; those end with a code of their own
        let b = bench(&format!("nested{i}"), &format!("AT='{}'; if [ -e \"$AT/once\" ]; then echo \"end $(now)\" >> \"$AT/log\"; exit 42; fi; touch \"$AT/once\"; {before} echo \"$SUITE_COMPLETE_TENUE\" > \"$AT/tenue\"\nTZ=UTC sh scripts/check.sh --all; echo $? >> \"$AT/codes\"; TZ=Asia/Tokyo sh scripts/run-tests.sh; echo $? >> \"$AT/codes\"", at.display()));
        let inode = || std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(b.base.join("proj/scripts/suite-lock.sh")).unwrap());
        let was = inode();
        let mut r = start(&b, "a", ALL, &[("TZ", "Europe/Paris")]);
        assert_eq!(r.code(), Some(7), "{}", r.says());
        assert_eq!(inode() != was, i == 1, "the script is another file only where it was replaced");
        assert_eq!(std::fs::read_to_string(b.base.join("tenue")).unwrap(), "1\n");
        assert_eq!(std::fs::read_to_string(b.base.join("codes")).unwrap(), "42\n42\n");
        assert_eq!(starts(&b), 3);
        assert!(!r.says().contains("waits its turn"), "{}", r.says());
    }
}

#[test]
fn real_programs_a_lock_file_that_cannot_be_opened_is_said_and_the_suite_runs() {
    if !has_lockf() { return; }
    for (i, cmd) in [ALL, TESTS].into_iter().enumerate() {
        let b = bench(&format!("shut{i}"), "true");
        let script = b.base.join("proj/scripts/suite-lock.sh");
        let lock = b.base.join("suite.lock").display().to_string();
        let text = std::fs::read_to_string(&script).unwrap();
        // its folder is not there
        std::fs::write(&script, text.replace(&lock, "/nowhere/at/all/suite.lock")).unwrap();
        let mut r = start(&b, "a", cmd, &[]);
        assert_eq!(r.code(), Some(7), "{}", r.says());
        assert!(r.says().contains("cannot be opened") && starts(&b) == 1, "{}", r.says());
        // it is there and may not be read
        std::fs::write(&script, &text).unwrap();
        std::fs::write(&lock, "").unwrap();
        std::fs::set_permissions(&lock, std::os::unix::fs::PermissionsExt::from_mode(0o000)).unwrap();
        let mut r = start(&b, "b", cmd, &[]);
        assert_eq!(r.code(), Some(7), "{}", r.says());
        assert!(r.says().contains("cannot be opened") && starts(&b) == 2, "{}", r.says());
    }
}

#[test]
fn real_programs_under_the_lock_of_the_boards_check_a_suite_runs_alone_and_two_run_one_after_the_other() {
    if !has_lockf() { return; }
    let b = bench("outer", "sleep 0.2");
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/package.json"), b.base.join("proj/package.json")).unwrap();
    // a stand-in for /private/tmp/suite-mac.lock, which the run of these very tests may hold
    let outer = b.base.join("outer.lock").display().to_string();
    let npm = ["lockf", "-k", outer.as_str(), "npm", "run", "check", "--", "--all"];
    let path = format!("{}:/usr/bin:/bin:{}", b.base.join("bin").display(), std::env::var("PATH").unwrap());
    let env = [("PATH", path.as_str())];
    let mut r = start(&b, "alone", &npm, &env);
    assert_eq!(r.code(), Some(7), "{}", r.says());
    let (mut x, mut y) = (start(&b, "x", &npm, &env), start(&b, "y", &npm, &env));
    let mut z = start(&b, "z", ALL, &[]); // and one with no outer lock, as an agent's
    assert_eq!((x.code(), y.code(), z.code()), (Some(7), Some(7), Some(7)), "{} {} {}", x.says(), y.says(), z.says());
    one_at_a_time(&b, 4);
}
