//! The guard of the board's own folder for Codex: the hook a human approves once on a machine (`board-guard`,
//! delegate/codex_guard.rs) refuses a board agent's shell command or patch that would write there, as Claude's does.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use sw::delegate::codex_guard::decision;
use sw::json::*;

/// What Codex hands its hook before a call (0.171.0).
fn call(tool: &str, command: &str, cwd: &Path) -> Value { json!({ "hook_event_name": "PreToolUse", "permission_mode": "bypassPermissions", "tool_name": tool, "cwd": cwd.display().to_string(), "tool_input": { "command": command } }) }
fn patch(what: &str, file: &str) -> String { format!("*** Begin Patch\n*** {what}: {file}\n+x\n*** End Patch") }
/// A task at work, with a reviewer in a pane of its own.
fn task_of(w: &World) -> Obj {
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Work");
    delegate(&id);
    let t = settle(&id);
    sw::store::tasks::update(&id, |t| { t.obj_mut("link").put("reviewer", json!({ "pane": "w9:p9" })); Ok(sw::store::tasks::Change::Write) }).unwrap();
    t
}

#[test]
fn a_codex_agent_s_shell_and_patch_write_in_the_board_only_its_own_files() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "codex" }), ..Default::default() });
    let t = task_of(&w);
    let id = t.t("id");
    let (home, note) = (sw::store::files::home_dir(), sw::flow::task::note_file(&t));
    let (report, verdict) = (sw::research::report_folder(&t).join("report.md"), sw::flow::task::review_dir(&t).join("verdict.json"));
    let env = |pane: &'static str, task: &str| { let task = task.to_string(); move |k: &str| match k { "HERDR_PROJECTS_ID" => Some(task.clone()).filter(|t| !t.is_empty()), "HERDR_PANE_ID" => Some(pane.to_string()), "HOME" => Some("/nowhere".to_string()), _ => None } };
    let no = |tool: &str, c: &str, pane: &'static str| decision(&call(tool, c, &w.root), &env(pane, &id)).is_some();
    let s = |p: &Path| p.display().to_string();
    let a = s(&home.join("data/a.json"));
    for c in [format!("echo x > {a}"), format!("echo x | tee {a}"), format!("cp f {a}"), format!("mv f {a}"), format!("sed -i '' s/a/b/ {a}"), format!("cat > {a} <<EOF\nx\nEOF"), format!("cd {} && echo x > a", s(&home)), format!("echo x > {}", s(&verdict)), format!("apply_patch <<'P'\n{}\nP", patch("Add File", &a))] {
        assert!(no("Bash", &c, "w1:p1"), "{c}");
    }
    let from_tree = format!("../{}/data/a.json", home.file_name().unwrap().to_str().unwrap());
    let moved = format!("*** Begin Patch\n*** Update File: f.txt\n*** Move to: {a}\n@@\n-x\n+y\n*** End Patch");
    for p in [patch("Add File", &a), patch("Update File", &a), patch("Delete File", &a), moved, patch("Update File", &s(&verdict)), format!("{}\n{}", patch("Add File", "ok.txt"), patch("Add File", &a))] { assert!(no("apply_patch", &p, "w1:p1"), "{p}"); }
    if home.parent() == w.root.parent() { assert!(no("apply_patch", &patch("Add File", &from_tree), "w1:p1")); }
    for c in [format!("echo x > {}", s(&note)), format!("sed -i '' s/a/b/ {}", s(&note)), format!("echo x > {}", s(&report)), format!("echo x > {}/x", s(&sw::temp::of(&t))), format!("cat {a}; ls {}", s(&home)), "echo x > f".into()] { assert!(!no("Bash", &c, "w1:p1"), "{c}"); }
    for f in [s(&note), s(&report), "f.txt".into()] { assert!(!no("apply_patch", &patch("Update File", &f), "w1:p1"), "{f}"); }
    // A line of the text that looks like a header is text.
    assert!(!no("apply_patch", &format!("*** Begin Patch\n*** Add File: f\n+*** Add File: {a}\n*** End Patch"), "w1:p1"));
    // A patch that is only shown, or written to a file elsewhere, is text; one that is applied is not, however it is given.
    let p = patch("Update File", &a);
    let shown = [format!("cat <<'EOF'\nExemple de sortie apply_patch\n{p}\nEOF"), format!("echo 'apply_patch: {p}'"), format!("cat > ex.md <<'EOF'\napply_patch\n{p}\nEOF"), format!("grep -n apply_patch f <<'EOF'\n{p}\nEOF"), format!("apply_patch <<'P'\n{}\nP\ncat <<'E'\n{p}\nE", patch("Add File", "ok.txt"))];
    let claude = sw::agents::board_guard::Guard::new(&[home.clone()], &[]);
    for c in &shown {
        assert!(!no("Bash", c, "w1:p1"), "{c}");
        assert!(sw::agents::board_guard::decision_in(&call("Bash", c, &w.root), &claude, &|_| None).is_none(), "Claude's: {c}");
    }
    let applied = [format!("cat <<'P' | apply_patch\n{p}\nP"), format!("apply_patch '{p}'"), format!("cd {} && apply_patch <<'P'\n{}\nP", s(&home), patch("Add File", "data/a.json")), format!("bash -lc \"apply_patch <<'P'\n{p}\nP\""), format!("env A=1 apply_patch <<'P'\n{p}\nP")];
    for c in &applied {
        assert!(no("Bash", c, "w1:p1"), "{c}");
        assert!(sw::agents::board_guard::decision_in(&call("Bash", c, &w.root), &claude, &|_| None).is_none(), "Claude's guard is as it was: {c}");
    }
    assert!(sw::agents::board_guard::decision_in(&call("apply_patch", &p, &w.root), &claude, &|_| None).is_none());
    // A context line of an update is text; an indented header after a new file is one.
    assert!(!no("apply_patch", &format!("*** Begin Patch\n*** Update File: f\n@@\n *** Add File: {a}\n-x\n*** End Patch"), "w1:p1"));
    assert!(no("apply_patch", &format!("*** Begin Patch\n*** Add File: f\n+x\n  *** Add File: {a}\n+x\n*** End Patch"), "w1:p1"));
    // Its reviewer has its own files.
    assert!(!no("Bash", &format!("echo x > {}", s(&verdict)), "w9:p9") && no("Bash", &format!("echo x > {}", s(&note)), "w9:p9"));
    // A Codex of yours, outside the board, is let alone; a task that is gone gives no file.
    assert!(decision(&call("Bash", &format!("echo x > {a}"), &w.root), &env("w1:p1", "")).is_none());
    assert!(decision(&call("Bash", &format!("echo x > {}", s(&note)), &w.root), &env("w1:p1", "proj/99")).is_some());
    // What it cannot read, or that writes nothing, passes.
    assert!(decision(&json!({}), &env("w1:p1", &id)).is_none());
    assert!(!no("Bash", &format!("python3 -c 'open(\"{a}\",\"w\")'"), "w1:p1"), "a program of its own is not read, as for Claude");
}

#[test]
fn real_programs_the_hook_answers_as_codex_reads_it() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "codex" }), ..Default::default() });
    let id = task_of(&w).t("id");
    let run = |task: Option<&str>, input: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_herdr-projects"));
        c.arg("board-guard").env("HERDR_PROJECTS_HOME", sw::store::files::home_dir()).env_remove("HERDR_PROJECTS_ID").env_remove("HERDR_PANE_ID").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(t) = task { c.env("HERDR_PROJECTS_ID", t); }
        let mut p = c.spawn().unwrap();
        let _ = p.stdin.take().unwrap().write_all(input.as_bytes());
        let o = p.wait_with_output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let bad = call("apply_patch", &patch("Add File", &sw::store::files::home_dir().join("data/a").display().to_string()), &w.root).to_string();
    let (code, out) = run(Some(&id), &bad);
    let d: Value = serde_json::from_str(&out).unwrap_or_default();
    assert_eq!((code, d.at("hookSpecificOutput").s("permissionDecision")), (Some(0), "deny"), "accepted: {out}");
    for (task, input) in [(None, bad.as_str()), (Some(id.as_str()), "no json"), (Some(id.as_str()), "")] { assert_eq!(run(task, input), (Some(0), String::new())); }
}

#[test]
fn a_patch_in_a_shell_call_counts_only_where_apply_patch_is_the_program_that_runs() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "codex" }), ..Default::default() });
    let home = sw::store::files::home_dir();
    let p = patch("Update File", &home.join("data/a.json").display().to_string());
    let guard = sw::agents::board_guard::Guard::new(&[home.clone()], &[]);
    let mut patches = sw::agents::board_guard::Guard::new(&[home.clone()], &[]);
    patches.patches = true;
    let codex = |c: &str| sw::agents::board_guard::decision_in(&call("Bash", c, &w.root), &patches, &|_| None).is_some();
    let claude = |c: &str| sw::agents::board_guard::decision_in(&call("Bash", c, &w.root), &guard, &|_| None).is_some();
    let prefixes = ["", "A=1 ", "env ", "env LC_ALL=C ", "env -i A=1 ", "env -u X ", "env -- ", "command ", "command -p ", "nohup ", "exec ", "exec -a x ", "nice ", "nice -n 5 ", "timeout 5 ", "timeout -s KILL 5 ", "timeout --signal=KILL 5 ", "sudo -n ", "sudo -u bob ", "stdbuf -o L ", "env A=1 nohup nice -n 5 ", "! ", "time "];
    let programs = ["grep -n apply_patch", "grep apply_patch f", "grep -e bash", "grep eval", "cat", "cat apply_patch", "sed -n 1,3p", "sed -n /apply_patch/p", "printf %s apply_patch", "printf '%s\\n' bash apply_patch"];
    // A text that another program reads, also one that would be commands to a shell.
    let (text, script) = (format!("apply_patch\n{p}"), format!("apply_patch <<'Q'\n{p}\nQ"));
    let shown = |pre: &str, prog: &str| -> Vec<String> {
        [&text, &script].into_iter().flat_map(|t| [format!("{pre}{prog} <<'E'\n{t}\nE"), format!("{pre}{prog} <<E\n{t}\nE"), format!("cat <<'E' | {pre}{prog}\n{t}\nE"), format!("{pre}{prog} {}", sw::util::shq(t))]).collect()
    };
    let applied = |pre: &str| vec![format!("{pre}apply_patch <<'E'\n{p}\nE"), format!("{pre}apply_patch <<E\n{p}\nE"), format!("cat <<'E' | {pre}apply_patch\n{p}\nE"), format!("printf '%s' {} | {pre}apply_patch", sw::util::shq(&p)), format!("{pre}/opt/bin/apply_patch {}", sw::util::shq(&p))];
    // The same inside other shells and blocks.
    let inside = |c: &str| vec![c.to_string(), format!("bash -lc {}", sw::util::shq(c)), format!("env A=1 sh -c {}", sw::util::shq(c)), format!("env A=1 nohup nice -n 5 bash -c {}", sw::util::shq(c)), format!("bash -euo pipefail <<'OUTER'\n{c}\nOUTER"), format!("cd /tmp && {c}"), format!("( {c}\n)"), format!("if\n{c}\nthen :; fi"), format!("bash <<'OUTER'\n{c}\nOUTER")];
    let (mut wrong, mut n) = (vec![], 0);
    for pre in prefixes {
        for c in programs.iter().flat_map(|g| shown(pre, g)).flat_map(|c| inside(&c)) { n += 1; if codex(&c) || claude(&c) { wrong.push(format!("refused: {c}")); } }
        for c in applied(pre).into_iter().flat_map(|c| inside(&c)) { n += 1; if !codex(&c) { wrong.push(format!("passes: {c}")); } if claude(&c) { wrong.push(format!("Claude's refuses: {c}")); } }
    }
    for c in [format!("bash x.sh <<'E'\n{script}\nE"), format!("command -v apply_patch <<'E'\n{p}\nE"), format!("env -S 'grep x' apply_patch <<'E'\n{p}\nE")] { if codex(&c) { wrong.push(format!("refused: {c}")); } }
    assert!(wrong.is_empty(), "{} of {n}:\n{}", wrong.len(), wrong.iter().take(6).cloned().collect::<Vec<_>>().join("\n---\n"));
}

/// The same literal `apply_patch` run in folder `dir`, said in every way. The flag: this machine's own programs run it.
fn same_patch_in(dir: &Path, p: &str) -> Vec<(String, bool)> {
    let (d, sq) = (q(dir), sw::util::shq);
    let run = format!("apply_patch <<'P'\n{p}\nP");
    let fed = |shell: &str| vec![format!("{shell} <<'OUTER'\n{run}\nOUTER"), format!("printf '%s\\n' {} | {shell}", sq(&run))];
    let mut inner: Vec<String> = vec![run.clone(), format!("apply_patch {}", sq(p))];
    for s in ["bash", "bash -s", "bash -es", "bash -e -s", "bash -se", "bash -es -- job", "bash -e -s -- job", "bash -s -- job", "bash -s job", "bash -euo pipefail -s -- job", "bash -eo pipefail", "bash -o pipefail -es job", "bash --norc -es job", "bash -", "bash /dev/stdin", "bash +e", "sh -es -- job", "zsh -fs -- job", "zsh -fes", "env A=1 bash -es -- job", "nohup bash -es job"] { inner.extend(fed(s)); }
    for s in ["bash -c", "bash -ec", "bash -ce", "bash -e -c", "bash -c -e", "bash -euo pipefail -c", "bash -co pipefail", "bash -lc", "bash --norc -c", "bash -c --", "sh -ec", "zsh -fc", "env A=1 bash -ec", "nice -n 5 bash -ce"] { inner.push(format!("{s} {}", sq(&run))); inner.push(format!("{s} {} job <<'N'\nno\nN", sq(&run))); }
    let mut out = vec![];
    for x in &inner {
        out.push((format!("cd {d} && {x}"), true));
        out.push((format!("( cd -- {d}\n{x}\n)"), true));
        out.push((format!("bash -c {}", sq(&format!("cd {d}; {x}"))), true));
        out.push((format!("env -C {d} bash -ec {}", sq(x)), true));
        out.push((format!("env -iC {d} PATH=\"$PATH\" bash -c {}", sq(x)), true));
        out.push((format!("env --chdir={d} bash -c {}", sq(x)), false));
    }
    for e in ["env -C @", "env -C@", "env -u X -C @ A=1", "env -uX -C @", "env - -C @", "nohup env -C @ nice -n5", "env -C / env -C @", "command env -C @", "env -C .. env -C @"] { for x in ["", "env B=1 "] { out.push((format!("{} {x}{run}", e.replace('@', &d)), !e.contains("- -C"))); } }
    for e in ["env --chdir=@", "env --chdir @", "env --chd=@", "env -vC @", "env --unset=X --chdir @ A=1", "sudo -D @", "sudo -n --chdir=@ -u bob", "timeout -k 5 5 env -C @", "timeout 5 env -C @", "stdbuf -oL env -C @"] { out.push((format!("{} {run}", e.replace('@', &d)), false)); }
    out.push((format!("cat <<'P' | env -C {d} apply_patch\n{p}\nP"), true));
    out
}

#[test]
fn real_programs_the_same_patch_said_in_any_way_gets_the_same_answer() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "codex" }), ..Default::default() });
    let home = sw::store::files::home_dir();
    let mut g = sw::agents::board_guard::Guard::new(&[home.clone()], &[]);
    g.patches = true;
    let judge = |c: &str, cwd: &Path| sw::agents::board_guard::decision_in(&call("Bash", c, cwd), &g, &|k| std::env::var(k).ok()).is_some();
    let p = patch("Add File", "data/a.json");
    let (tree, mut wrong, mut n) = (w.base.join("a tree"), vec![], 0);
    std::fs::create_dir_all(&tree).unwrap();
    // What stands for Codex's program says where it ran, and what it was given.
    let (bin, mark) = (w.base.join("bin"), w.base.join("mark"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("apply_patch"), format!("#!/bin/sh\n[ $# -gt 0 ] && t=\"$1\" || t=$(cat)\ncase \"$t\" in *'Add File: data/a.json'*) pwd -P >> {};; esac\n", q(&mark))).unwrap();
    let _ = Command::new("chmod").arg("755").arg(bin.join("apply_patch")).status();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
    let at = |d: &Path| format!("{}\n", std::fs::canonicalize(d).unwrap().display());
    for (from, dir, want) in [(&tree, &home, true), (&home, &tree, false)] {
        for (c, here) in same_patch_in(dir, &p) {
            n += 1;
            if judge(&c, from) != want { wrong.push(format!("{}: {c}", if want { "passes" } else { "refused" })); }
            if !here || !want || (c.contains("zsh") && !Path::new("/bin/zsh").exists()) { continue; }
            let _ = std::fs::remove_file(&mark);
            let o = Command::new("bash").args(["-c", &c]).current_dir(from).env("PATH", &path).stdin(Stdio::null()).output().unwrap();
            if std::fs::read_to_string(&mark).unwrap_or_default() != at(dir) { wrong.push(format!("Bash does not run it there: {c}: {}", String::from_utf8_lossy(&o.stderr))); }
        }
    }
    // Nothing runs it: a script's own file, a look at the words, no run at all.
    for s in ["bash x.sh", "bash -e x.sh", "bash -o pipefail x.sh", "bash -n", "bash -ns job", "bash -- x.sh", "bash -c true", "bash -ec true job"] { let c = format!("cd {} && {s} <<'OUTER'\napply_patch <<'P'\n{p}\nP\nOUTER", q(&home)); if judge(&c, &tree) { wrong.push(format!("refused: {c}")); } }
    assert!(wrong.is_empty(), "{} of {n}:\n{}", wrong.len(), wrong.iter().take(8).cloned().collect::<Vec<_>>().join("\n---\n"));
}
fn q(p: &Path) -> String { sw::util::shq(&p.display().to_string()) }
