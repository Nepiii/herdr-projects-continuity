//! What still runs past the cap of a turn's wait (agents/measured.rs): the board's report, `git add`, `git commit`,
//! git's reads and `cd`, chained; and what stays refused, the commands EXP-123 had refused on 08/12 among them.
use super::measured::{at, call, run, task_folder, turn_of, S};
use crate::common::*;
use serde_json::json;
use sw::agents::measured::start;
use sw::json::*;

/// What passes past the cap: the board's report (with `2>&1` and a `| tail`), `git add`, `git commit`, git's reads and
/// `cd`, chained.
pub(super) const WAYS_OUT: [&str; 15] = [
    "'/x/bin/herdr-projects' report r/1 --state ready --msg \"done; ok\"",
    "/x/bin/herdr-projects report r/1 --state working --eta 10 --msg \"Échec du contrôle ; à relancer\" 2>&1 | tail -1",
    "/x/bin/herdr-projects report r/1 --state ready 2>&1 | head -n 5",
    "git add -A && git commit -m \"Plafond : garder une issue\"",
    "cd /w && git add src/a.rs tests/b.rs && git commit -q -m 'x' 2>&1 | tail -3",
    "git status --short; git log --oneline -3 | head -3",
    "git diff --stat || git show HEAD --stat | tail -n 20",
    "git rev-parse HEAD",
    "git commit -F - <<'EOF'\nmessage; sleep 20\nEOF",
    "git add .\ngit commit -m x\n/x/bin/herdr-projects report r/1 --state ready --msg ok",
    "git log -1 | tail -c +2",
    "cd /w",
    "/x/bin/herdr-projects report r/1 --state working 2>&1 |\n  tail -1",
    "git log -3 | tail -n5 | head --lines=2 -q",
    "git log | head -5",
];
/// What stays refused past the cap: a wait, a loop, anything in the background, a substitution or a subshell, another
/// program, a `tail` that follows or reads a file.
pub(super) const NO_WAY_OUT: [&str; 31] = [
    "/x/bin/herdr-projects report r/1; date",
    "/x/bin/herdr-projects report r/1 --msg \"$(date)\"",
    "/x/bin/herdr-projects list",
    "herdr-projects report r/1",
    "/y/herdr-projects report r/1",
    "./herdr-projects report r/1",
    "git add . && sleep 20",
    "git commit -m \"$(sleep 20; echo x)\"",
    "git status & wait",
    "(sleep 20); git status",
    "git status; sleep 20",
    "while true; do git status; done",
    "until git status; do sleep 3; done",
    "git push",
    "git pull",
    "git status | tail -f",
    "git status | tail -F -n 3",
    "git status | tail --follow=name",
    "tail -1 /tmp/x.log",
    "git log | tail -n 3 /tmp/x.log",
    "cd $(sleep 20; echo /w)",
    "F=1 git status",
    "git log >\"$(printf /dev/null)\"",
    "git commit -F - <<EOF\n$(printf x)\nEOF",
    "git commit -F - <<EOF\n`printf x`\nEOF",
    "git log > >(cat)",
    "git log --oneline -1 | tail --fol 123",
    "git log | tail --re -n 2",
    "git log --oneline -1 | head -- 123",
    "git log | head 123",
    "git log | tail +5",
];

/// The commands EXP-123 had refused on 08/12, past the cap, played again: its report and its commit now run, its wait
/// is still refused.
#[test]
fn real_programs_past_the_cap_the_refused_commands_of_exp_123_find_their_way_out() {
    let w = world();
    let d = task_folder(&w);
    std::fs::write(d.join("wait-measured.json"), json!({ "s": turn_of("t1", 1_230_000_000_000, 1_230_000_000_000) }).to_string()).unwrap();
    let report = "/x/bin/herdr-projects report expeditions-board/123 --state working --eta 10 --msg \"Échec du contrôle : test TCK-2133 hors délai sous forte charge (39 pour 16 cœurs) ; tests de l'intervention allégés, non commités, contrôle à relancer\" 2>&1 | tail -1";
    let ran = |cmd: &str| run(Some(&d), &call("PreToolUse", "t1", "a", cmd).to_string());
    for (cmd, passes) in [
        (report, true),
        ("git add test/reprise-confirmations-intervention.test.mjs && git commit -m \"Tests de l'intervention allégés\"", true),
        ("sleep 20", false),
        ("grep -n \"^const SCRIPT\\|^import\" test/reprise-confirmations-intervention.test.mjs | head", false),
    ] {
        let (code, out, _) = ran(cmd);
        assert_eq!(code == 0 && out.is_empty(), passes, "{cmd}");
        // The cap alone, whatever the text filter says before it.
        let mut o = Obj::new();
        o.put("s", turn_of("t1", 1_230 * S, 1_230 * S));
        assert_eq!(start(&mut o, &call("PreToolUse", "t1", "a", cmd), at(1_300, 0), "/x/bin/herdr-projects").is_none(), passes, "{cmd}");
    }
}

/// Claude Code's own way to send a command to the background is no way out either.
#[test]
fn past_the_cap_a_git_read_sent_to_the_background_is_refused() {
    let mut o = Obj::new();
    o.put("s", turn_of("t1", 811 * S, 811 * S));
    let mut c = call("PreToolUse", "t1", "a", "git status");
    assert!(start(&mut o, &c, at(900, 0), "/x/bin/herdr-projects").is_none());
    c["tool_input"]["run_in_background"] = json!(true);
    assert!(start(&mut o, &c, at(900, 0), "/x/bin/herdr-projects").is_some());
}
