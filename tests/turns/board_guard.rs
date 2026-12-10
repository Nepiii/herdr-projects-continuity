//! The guard of the board's own folder (agents/board_guard.rs): a Claude Code agent's shell command, Edit or Write that
//! would change a file there is refused, but for the files its rules give it; reading passes. Bash itself judges the
//! commands these tests name (`real_programs_…`).
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use sw::agents::board_guard::{decision_in, Guard};
use sw::json::*;

const REFUSED: &[&str] = &[
    // The forms the rule names: redirection, tee, cp, mv, sed -i, here-document.
    "echo x > ~/.herdr-projects/data/a.json", "echo x >> \"$HOME/.herdr-projects/data/task.json\"", "echo x >| ~/.herdr-projects/a", "ls nothing &> ~/.herdr-projects/a", "ls nothing 2>${HOME}/.herdr-projects/a", "echo x >~/'.herdr-projects'/a",
    "echo x | tee ~/.herdr-projects/a", "echo x | tee -a out.txt ~/.herdr-projects/data/task.json >/dev/null",
    "cp in.txt ~/.herdr-projects/a", "cp in.txt ~/.herdr-projects/data/", "cp in.txt ~/.herdr-projects/data/tasks/r/1", 
    "mv in.txt ~/.herdr-projects/a", "mv ~/.herdr-projects/data/task.json ./out.json",
    "sed -i.bak s/a/b/ ~/.herdr-projects/data/task.json", "sed -i.bak -e s/a/b/ ~/.herdr-projects/data/task.json", "perl -pi -e s/a/b/ ~/.herdr-projects/data/task.json",
    "cat > ~/.herdr-projects/a <<'EOF'\nx\nEOF", "cat <<EOF > ~/.herdr-projects/a\nx\nEOF", "cat <<EOF | tee ~/.herdr-projects/a\nx\nEOF",
    // The same, however the shell is asked for it.
    "cd ~/.herdr-projects && echo x > a", "cd ~/.herdr-projects/data; sed -i.bak s/a/b/ task.json", "(cd ~/.herdr-projects; echo x > a)", "pushd ~/.herdr-projects >/dev/null; echo x > a",
    "B=~/.herdr-projects; echo x > $B/a", "B=$HOME/.herdr-projects D=$HOME; echo x > \"$B/a\"", "export B=~/.herdr-projects; echo x > \"${B}/a\"", "echo x > ${NOPE:-~/.herdr-projects}/a",
    "for f in ~/.herdr-projects/data/*.json; do echo x > \"$f\"; done", "for f in a b; do echo x > ~/.herdr-projects/$f; done", "if true; then echo x > ~/.herdr-projects/a; fi", "while true; do echo x > ~/.herdr-projects/a; break; done", "case x in x) echo x > ~/.herdr-projects/a;; esac",
    "echo x > $(echo ~/.herdr-projects)/a", "echo x > \"$(dirname ~/.herdr-projects/data)/a\"", "echo \"$(echo x > ~/.herdr-projects/a)\"", "echo `echo x > ~/.herdr-projects/a`", "echo \"$(echo ')'; echo x > ~/.herdr-projects/a)\"",
    "cat <<EOF\n$(echo x > ~/.herdr-projects/a)\nEOF", "cat <<'EOF' >/dev/null\nit's\nEOF\necho x > ~/.herdr-projects/a",
    "bash -c 'echo x > ~/.herdr-projects/a'", "sh -c \"echo x > $HOME/.herdr-projects/a\"", "bash <<'EOF'\necho x > ~/.herdr-projects/a\nEOF", "echo 'echo x > ~/.herdr-projects/a' | bash", "bash <<< 'echo x > ~/.herdr-projects/a'", "eval 'echo x > ~/.herdr-projects/a'",
    "env A=1 cp in.txt ~/.herdr-projects/a", "command cp in.txt ~/.herdr-projects/a", "/bin/cp in.txt ~/.herdr-projects/a", "nohup cp in.txt ~/.herdr-projects/a 2>/dev/null", "! cp in.txt ~/.herdr-projects/a", "true&&cp in.txt ~/.herdr-projects/a", "true;echo x>~/.herdr-projects/a",
    "ls ~/.herdr-projects/data/task.json | xargs rm", "echo in.txt | xargs -I{} cp {} ~/.herdr-projects/a", "find ~/.herdr-projects/data -name task.json -exec rm {} \\;", "find ~/.herdr-projects/data -name task.json -delete", "ls ~/.herdr-projects/data/task.json | while read -r f; do rm \"$f\"; done",
    "echo x | tee >(cat > ~/.herdr-projects/a) >/dev/null; sleep 0.2", "echo x > >(cat > ~/.herdr-projects/a); sleep 0.2",
    "echo x > ~/.herdr-projects/../.herdr-projects/a", "echo x | tee ~/{w,.herdr-projects}/a", "echo x > ~/.herdr-projec*/data/task.json", "echo x > ./link/a", "echo x > dangling", "echo x > $'\\x2e./.herdr-projects/a'", "echo x \\\n  > ~/.herdr-projects/a",
    "touch ~/.herdr-projects/a", "mkdir -p ~/.herdr-projects/new/dir", "rm -rf ~/.herdr-projects/data", "ln -s /etc/hosts ~/.herdr-projects/a", "truncate -s 0 ~/.herdr-projects/data/task.json", "dd if=in.txt of=$HOME/.herdr-projects/a 2>/dev/null", "install in.txt ~/.herdr-projects/a",
    // Beside a trusted file, or another task's.
    "echo x > ~/.herdr-projects/data/tasks/r/1/task.json", "echo x > ~/.herdr-projects/data/tasks/r/1/closing-note.md.old", "echo x > \"$(dirname ~/.herdr-projects/data/tasks/r/1/closing-note.md)/task.json\"", "echo x > ~/.herdr-projects/reports/r/1/../2.md", "mkdir -p ~/.herdr-projects/reports/r/12",
    // Beside its own task's folder, or in it.
    "mkdir -p ~/.herdr-projects/data/tasks/r/1/sub", "mkdir -p ~/.herdr-projects/data/tasks/r/1 ~/.herdr-projects/data/tasks/r/3", "mkdir -p ~/.herdr-projects/data/tasks/r/1/between/..", "mkdir -p ~/.herdr-projects/data/tasks/r/1 && echo x > ~/.herdr-projects/data/tasks/r/1/task.json",
    // A copy kept beside a trusted file is another file.
    "sed -i.bak s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md", "cd ~/.herdr-projects/data/tasks/r/1 && sed -i.bak -e s/a/b/ closing-note.md", "sed -ie s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md", "perl -pi.bak -e s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md",
    // A folder changed to in this shell holds for what follows; in a pipeline or behind `&`, only there.
    "cd ~/.herdr-projects && ls | cat; echo x > a", "{ cd ~/.herdr-projects; }; echo x > a", "true | { cd ~/.herdr-projects; echo x > a; }", "for i in 1; do cd ~/.herdr-projects; done; echo x > a", "if cd ~/.herdr-projects; then echo x > a; fi", "cd ~/.herdr-projects |\ncat; cd ~/.herdr-projects; echo x > a", "cd ~/.herdr-projects && echo x > a & wait",
];
/// Refused too, and left out of what Bash judges: they differ between systems (GNU's and BSD's `sed` and `cp`, Bash 3.2
/// and zsh), or only another shell writes there.
const REFUSED_SOMEWHERE: &[&str] = &[
    "sed -i s/a/b/ ~/.herdr-projects/data/task.json", "sed -i '' s/a/b/ ~/.herdr-projects/data/task.json", "sed -i '' -e s/a/b/ ~/.herdr-projects/data/task.json", "sed -Ei s/a/b/ ~/.herdr-projects/data/task.json", "sed --in-place=.bak s/a/b/ ~/.herdr-projects/data/task.json", "gsed -i -e s/a/b/ -- ~/.herdr-projects/data/task.json",
    "cp -t ~/.herdr-projects/data in.txt", "cp --target-directory=$HOME/.herdr-projects/data in.txt", "echo \"$(cat <<'EOF'\ndon't\nEOF\n)\" && echo x > ~/.herdr-projects/a", "echo x > ~/{.herdr-projects/a,out}", "sudo -n tee ~/.herdr-projects/a < in.txt", "timeout 5 cp in.txt ~/.herdr-projects/a", "zsh -lc 'echo x > ~/.herdr-projects/a'",
    "sed -i .bak s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md", "sed -i bak -e s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md", "sed --in-place=.bak s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md", "sed -i .é s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md", "sed -i '.b k' s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md", "sed -i é s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md", "cp -b in.txt ~/.herdr-projects/data/tasks/r/1/closing-note.md", "mv --backup=numbered in.txt ~/.herdr-projects/data/tasks/r/1/closing-note.md", "install -b in.txt ~/.herdr-projects/data/tasks/r/1/closing-note.md", "rsync -t in.txt ~/.herdr-projects/a", "rsync -b in.txt ~/.herdr-projects/data/tasks/r/1/closing-note.md", "cp -vt ~/.herdr-projects/data in.txt",
];
/// Edits of its closing note that keep no copy, from its task's folder: each pair of flags as BSD's and GNU's `sed` take
/// them (what one refuses to run changes nothing there).
fn note_edits() -> Vec<String> {
    let mut out = vec![];
    for script in ["s/a/b/", "'s|a|b|'", "'s#a#b#;s/c/d/'"] {
        for f in ["-i ''", "-E -i ''", "-i '' -E", "-Ei ''", "-nE -i ''", "-n -E -i ''", "-ni ''", "-I ''", "-E -I ''", "-u -i ''", "-r -i ''", "-i", "-E -i", "-Ei", "-i -E", "-ri", "-s -i", "--in-place", "-E --in-place", "--regexp-extended -i"] {
            for e in ["", "-e ", "-E -e "] {
                // BSD takes the flag after a bare `-i` for the ending of a copy it keeps.
                let flag_after = (f.ends_with('i') && !f.contains("in-place") || f == "-i -E") && (f == "-i -E" || !e.is_empty());
                if flag_after && cfg!(target_os = "macos") { continue; }
                out.push(format!("cd ~/.herdr-projects/data/tasks/r/1 && sed {f} {e}{script} closing-note.md"));
            }
        }
    }
    for f in ["-pi -e", "-i -pe", "-p -i -e", "-pi -E", "-0pi -e"] { out.push(format!("cd ~/.herdr-projects/data/tasks/r/1 && perl {f} 's|a|b|' closing-note.md")); }
    out
}
const PASSES: &[&str] = &[
    // Reading.
    "cat ~/.herdr-projects/data/task.json", "ls -la ~/.herdr-projects ~/.herdr-projects/data", "grep -rn x ~/.herdr-projects", "sed -n 1,3p ~/.herdr-projects/data/task.json", "cp ~/.herdr-projects/data/task.json ./copy.json", "cat < ~/.herdr-projects/data/task.json > copy.json", "find ~/.herdr-projects -name '*.json' -exec grep -l x {} +", "cd ~/.herdr-projects && ls data && cat data/task.json 2>/dev/null", "cat ~/.herdr-projects/data/task.json | tee out.txt >/dev/null", "n=$(cat ~/.herdr-projects/data/task.json); echo \"$n\" > out.txt", "find ~/.herdr-projects/data -name '*.json' | xargs cat", "ls ~/.herdr-projects/data/task.json | xargs -I{} cp {} out.txt", "wc -l ~/.herdr-projects/data/*.json 2>&1", "diff ~/.herdr-projects/data/task.json in.txt >/dev/null",
    // The files its rules give it.
    "echo x > ~/.herdr-projects/data/tasks/r/1/closing-note.md", "cat > ~/.herdr-projects/data/tasks/r/1/closing-note.md <<'EOF'\nsee ~/.herdr-projects > x\nEOF", "cp in.txt ~/.herdr-projects/data/tasks/r/1/closing-note.md", "cd ~/.herdr-projects/data/tasks/r/1 && echo x > closing-note.md && sed -i.bak s/a/b/ ~/w/in.txt", "echo x | tee -a ~/.herdr-projects/data/tasks/r/1/closing-note.md", "mkdir -p ~/.herdr-projects/data/tasks/r/1", "mkdir -p \"$HOME/.herdr-projects/data/tasks/r/1/\" && echo x > ~/.herdr-projects/data/tasks/r/1/closing-note.md", "cp in.txt closing-note.md && mv closing-note.md ~/.herdr-projects/data/tasks/r/1/",
    "mkdir -p ~/.herdr-projects/reports/r/1/img && cp in.txt ~/.herdr-projects/reports/r/1/img/", "cat > ~/.herdr-projects/reports/r/1/report.md <<EOF\nx\nEOF", "cd ~/.herdr-projects/reports/r/1 && echo x > index.html && sed -i.bak s/x/y/ index.html && rm index.html", "D=~/.herdr-projects/reports/r/1; for f in a b; do echo $f > \"$D/$f.md\"; done", "mkdir -p \"$TMPDIR/x\" && echo x > $TMPDIR/x/y", "mv in.txt ~/tmp/ && sed -i.bak s/a/b/ ~/tmp/in.txt",
    "sed -i.bak s/a/b/ ~/tmp/../w/in.txt", "perl -pi -e s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md", "echo a > ~/.herdr-projects/reports/r/1/x && sed -i.bak s/a/b/ ~/.herdr-projects/reports/r/1/x",
    // A folder changed to in a shell of its own.
    "cd ~/.herdr-projects | cat; printf 'ok\\n' > out.txt", "cd ~/.herdr-projects | cat && echo x > out.txt", "true | cd ~/.herdr-projects; echo x > out.txt", "cd ~/.herdr-projects |\n cat\necho x > out.txt", "{ cd ~/.herdr-projects; ls; } | cat; echo x > out.txt", "ls | while read f; do cd ~/.herdr-projects; done; echo x > out.txt", "if cd ~/.herdr-projects; then ls; fi | cat; echo x > out.txt", "cd ~/.herdr-projects & wait; echo x > out.txt", "cd ~/.herdr-projects && ls & wait; echo x > out.txt", "case a in a) cd ~/.herdr-projects;; esac | cat; echo x > out.txt",
    // Elsewhere, whatever is said of the board.
    "echo x > out.txt", "echo '> ~/.herdr-projects/a'", "echo \"cp x ~/.herdr-projects/a\" > out.txt", "grep -n '> ~/.herdr-projects' in.txt; true", "cat <<'EOF' > out.txt\necho x > ~/.herdr-projects/a\n$(echo x > ~/.herdr-projects/a)\nEOF", "echo x # > ~/.herdr-projects/a", "echo x > ~/.herdr-projects-old", "sed -i.bak 's|~/.herdr-projects|x|' in.txt", "(cd ~/.herdr-projects && ls) >/dev/null; echo x > out.txt", "cd ~/.herdr-projects && cd ~/w && echo x > out.txt", "echo $((3 > 2))", "ls nothing 2>/dev/null; echo x >&2", "git log --grep='> ~/.herdr-projects/a' >/dev/null 2>&1; true", "", "echo \"unclosed",
];

struct Place { _w: World, home: PathBuf, cwd: PathBuf, guard: Guard }
impl Place {
    fn new() -> Place {
        let w = world();
        let p = Place { home: w.base.join("home"), cwd: w.base.join("home/w"), guard: Guard::new(&[], &[]), _w: w };
        p.fill();
        let b = p.board();
        let guard = Guard::new(&[b.clone()], &[b.join("data/tasks/r/1/closing-note.md"), b.join("reports/r/1"), p.home.join("tmp"), p.home.clone()]);
        Place { guard, ..p }
    }
    fn board(&self) -> PathBuf { self.home.join(".herdr-projects") }
    fn fill(&self) {
        for d in [self.board(), self.cwd.clone(), self.home.join("tmp")] { let _ = std::fs::remove_dir_all(&d); }
        for d in ["data/tasks/r/1", "data/tasks/r/2", "reports/r/1"] { std::fs::create_dir_all(self.board().join(d)).unwrap(); }
        for f in ["data/task.json", "data/tasks/r/1/task.json", "data/tasks/r/1/closing-note.md"] { std::fs::write(self.board().join(f), "a\n").unwrap(); }
        std::fs::create_dir_all(&self.cwd).unwrap(); std::fs::create_dir_all(self.home.join("tmp")).unwrap();
        std::fs::write(self.cwd.join("in.txt"), "a\n").unwrap();
        std::os::unix::fs::symlink(self.board(), self.cwd.join("link")).unwrap();
        std::os::unix::fs::symlink(self.board().join("data/new.json"), self.cwd.join("dangling")).unwrap();
    }
    fn env(&self, k: &str) -> Option<String> { match k { "HOME" => Some(self.home.display().to_string()), "TMPDIR" => Some(self.home.join("tmp").display().to_string()), _ => None } }
    fn call(&self, tool: &str, input: Value) -> Option<Value> { decision_in(&json!({ "hook_event_name": "PreToolUse", "tool_name": tool, "cwd": self.cwd.display().to_string(), "tool_input": input }), &self.guard, &|k| self.env(k)) }
    fn refused(&self, cmd: &str) -> bool { self.call("Bash", json!({ "command": cmd })).is_some() }
    /// What is in the board's folder and is not this agent's own.
    fn state(&self) -> BTreeMap<PathBuf, String> {
        fn walk(d: &Path, out: &mut BTreeMap<PathBuf, String>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                let link = std::fs::symlink_metadata(&p).unwrap().is_symlink();
                if p.is_dir() && !link { out.insert(p.clone(), "dir".into()); walk(&p, out); } else { out.insert(p.clone(), if link { "link".into() } else { std::fs::read_to_string(&p).unwrap_or_default() }); }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.board(), &mut out);
        out.retain(|p, _| !p.starts_with(self.board().join("reports/r/1")) && !p.ends_with("tasks/r/1/closing-note.md"));
        out
    }
}

#[test]
fn a_shell_command_that_writes_in_the_boards_folder_is_refused_and_one_that_reads_or_writes_its_own_files_is_not() {
    let p = Place::new();
    let passed: Vec<_> = REFUSED.iter().chain(REFUSED_SOMEWHERE).filter(|c| !p.refused(c)).collect();
    let refused: Vec<_> = PASSES.iter().filter(|c| p.refused(c)).collect();
    let edits: Vec<String> = note_edits().into_iter().filter(|c| p.refused(c)).collect();
    for c in ["sed -i -e s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md", "sed -Ei -e s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md", "sed -i -E s/a/b/ ~/.herdr-projects/data/tasks/r/1/closing-note.md"] { assert_eq!(p.refused(c), cfg!(target_os = "macos"), "{c}"); }
    assert!(edits.is_empty(), "should pass: {edits:#?}");
    assert!(passed.is_empty() && refused.is_empty(), "should be refused: {passed:#?}\nshould pass: {refused:#?}");
    // In zsh the last command of a pipeline runs in the shell itself.
    let zsh = |k: &str| if k == "SHELL" { Some("/bin/zsh".to_string()) } else { p.env(k) };
    let last = json!({ "tool_name": "Bash", "cwd": p.cwd.display().to_string(), "tool_input": { "command": "true | cd ~/.herdr-projects; echo x > a" } });
    assert!(decision_in(&last, &p.guard, &zsh).is_some());
    // A shell of its own reads its commands its own way.
    let nested = |sh: &str| json!({ "tool_name": "Bash", "cwd": p.cwd.display().to_string(), "tool_input": { "command": format!("{sh} -c 'true | cd ~/.herdr-projects; echo x > a'") } });
    assert!(decision_in(&nested("bash"), &p.guard, &zsh).is_none() && decision_in(&nested("sh"), &p.guard, &zsh).is_none());
    assert!(decision_in(&nested("zsh"), &p.guard, &|k| p.env(k)).is_some());
    // A shell command of another tool is one too; the cwd of the call is the folder it runs in.
    assert!(p.call("Monitor", json!({ "command": "echo x > ~/.herdr-projects/a" })).is_some());
    let there = json!({ "tool_name": "Bash", "cwd": p.board().display().to_string(), "tool_input": { "command": "echo x > a" } });
    assert!(decision_in(&there, &p.guard, &|k| p.env(k)).is_some());
}

/// `mkdir -p` of its own task's folder makes nothing when it is there, and passes; any other path, option or command
/// on it is refused as before, though most of them change nothing either.
#[test]
fn mkdir_p_of_its_own_task_folder_that_is_there_passes_and_nothing_beside_it() {
    let p = Place::new();
    for c in ["mkdir -p ~/.herdr-projects/data/tasks/r/1", "mkdir -p ~/.herdr-projects/data/tasks/r/1/", "mkdir -p \"$HOME/.herdr-projects/data/tasks/r/1\""] { assert!(!p.refused(c), "should pass: {c}"); }
    for c in ["mkdir -p ~/.herdr-projects/data/tasks/r/2", "mkdir -p ~/.herdr-projects/data/tasks", "mkdir ~/.herdr-projects/data/tasks/r/1", "mkdir -pv ~/.herdr-projects/data/tasks/r/1", "mkdir -p -m 700 ~/.herdr-projects/data/tasks/r/1", "mkdir --parents ~/.herdr-projects/data/tasks/r/1", "mkdir -p -- ~/.herdr-projects/data/tasks/r/1", "touch ~/.herdr-projects/data/tasks/r/1", "rmdir ~/.herdr-projects/data/tasks/r/1", "mkdir -p ~/.herdr-projects/data/tasks/r/1/sub", "mkdir -p ~/.herdr-projects/data/tasks/r/1/between/..", "mkdir -p ~/.herdr-projects/data/tasks/r/1/sub/../", "mkdir -p ~/.herdr-projects/data/tasks/r/1 elsewhere", "mkdir -p elsewhere ~/.herdr-projects/data/tasks/r/1", "mkdir -p ~/.herdr-projects/data/tasks/r/1 ~/.herdr-projects/data/tasks/r/1", "cd ~/.herdr-projects/data/tasks && mkdir -p r/1", "mkdir -p ~/.herdr-projects/data/tasks/r/1//", "mkdir -p ~/.herdr-projects/data/tasks/./r/1", "mkdir -p ~/w/link/data/tasks/r/1"] {
        assert!(p.refused(c), "should be refused: {c}");
    }
    // Not there yet: making it is a write in the board's folder.
    std::fs::remove_dir_all(p.board().join("data/tasks/r/1")).unwrap();
    assert!(p.refused("mkdir -p ~/.herdr-projects/data/tasks/r/1"));
    // A reviewer, who has no closing note, has no task folder of its own.
    p.fill();
    let reviewer = Guard::new(&[p.board()], &[p.board().join("data/tasks/r/1/review")]);
    let call = json!({ "tool_name": "Bash", "cwd": p.cwd.display().to_string(), "tool_input": { "command": "mkdir -p ~/.herdr-projects/data/tasks/r/1" } });
    assert!(decision_in(&call, &reviewer, &|k| p.env(k)).is_some());
}

/// Bash is the judge: every command of the first list changes the board's folder when it runs, none of the second does.
#[test]
fn real_programs_bash_agrees_about_what_writes_in_the_boards_folder() {
    let p = Place::new();
    let mut wrong = vec![];
    let edits = note_edits();
    let passes: Vec<&str> = PASSES.iter().copied().chain(edits.iter().map(String::as_str)).collect();
    for (list, changes) in [(REFUSED, true), (&passes[..], false)] {
        for cmd in list {
            p.fill();
            let was = p.state();
            let _ = std::process::Command::new("bash").args(["-c", cmd]).current_dir(&p.cwd).env_clear()
                .env("HOME", &p.home).env("TMPDIR", p.home.join("tmp")).env("PATH", std::env::var("PATH").unwrap()).output().unwrap();
            if (p.state() != was) != changes { wrong.push((changes, cmd.to_string())); }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Is this file closed by these `deny` rules, read as Claude Code reads them (board_guard/rules.rs)?
fn closed(rules: &[String], file: &Path) -> bool {
    rules.iter().any(|r| {
        let pat = r.strip_prefix("Edit(/").and_then(|r| r.strip_suffix(')')).unwrap();
        let (mut re, mut cs) = (String::from("^"), pat.strip_suffix("/**").map(|p| format!("{p}/")).unwrap_or(pat.into()).chars().collect::<Vec<_>>().into_iter());
        while let Some(c) = cs.next() {
            match c {
                '*' => re += "[^/]*", '?' => re += "[^/]",
                '\\' => re += &regex::escape(&cs.next().unwrap().to_string()),
                '[' => { let class: String = cs.by_ref().take_while(|c| *c != ']').collect(); assert!(!class.starts_with(['!', '^']) && !class.contains(['*', '?']), "{class}"); re += &format!("[{}]", class.replace('&', "\\&").replace('~', "\\~")); }
                c => re += &regex::escape(&c.to_string()),
            }
        }
        if !pat.ends_with("/**") { re += "(/|$)"; }
        regex::Regex::new(&re).unwrap().is_match(&file.display().to_string())
    })
}

#[test]
fn edit_and_write_in_the_boards_folder_are_denied_but_for_the_files_its_rules_give_it() {
    let p = Place::new();
    let b = p.board();
    let rules = sw::agents::board_guard::rules::deny(&[b.clone()], &[b.join("data/tasks/r/1/closing-note.md"), b.join("reports/r/1"), p.home.join("tmp"), p.home.clone()]);
    for f in ["a", "settings/config.json", "data/task.json", "data/tasks/r/1/task.json", "data/tasks/r/1/closing-note.md.bak", "data/tasks/r/1/clo", "data/tasks/r/1/c[", "data/tasks/r/2/closing-note.md", "data/tasks/r/12/closing-note.md", "data/tasks/s/1/closing-note.md", "reports/r/2/report.md", "reports/r/12.md", "reports/x", "data/é.json", "data/(x)", "data/ x", "data/-x", "data/Zed", "dat", "datas/x"] { assert!(closed(&rules, &b.join(f)), "{f}"); }
    for f in ["data/tasks/r/1/closing-note.md", "reports/r/1/report.md", "reports/r/1/img/a.png"] { assert!(!closed(&rules, &b.join(f)), "{f}"); }
    for f in [p.cwd.join("in.txt"), p.home.join(".herdr-projects-old"), p.home.join("tmp/x")] { assert!(!closed(&rules, &f), "{}", f.display()); }
    // An agent with no file there: the whole folder.
    assert_eq!(sw::agents::board_guard::rules::deny(&[b.clone()], &[]), [format!("Edit(/{}/**)", b.display())]);
    // The hook leaves these tools to the rules, reading to the agent, and a call it cannot read alone.
    for tool in ["Edit", "Write", "Read"] { assert_eq!(p.call(tool, json!({ "file_path": b.join("a").display().to_string() })), None); }
    assert_eq!(decision_in(&json!({}), &p.guard, &|_| None), None);
    // Started by an older board, the hook names no folder: it guards none.
    assert_eq!(decision_in(&json!({ "tool_name": "Bash", "tool_input": { "command": "echo x > /a" } }), &Guard::from_args(&[]), &|_| None), None);
}

#[test]
fn an_agent_is_started_with_the_guard_and_the_files_its_rules_name() {
    let w = world();
    let t = obj(json!({ "id": "repo/1", "repo": "repo", "n": 1, "worktree": w.base.join("tree").display().to_string() }));
    let home = sw::store::files::home_dir();
    let guard = |t: &Obj, role: &str| {
        let h = sw::agents::adapter::Hook { shim: "/bin/board".into(), id: "repo/1".into(), role: role.into(), token: "t".into(), round: 0, dir: w.base.clone(), trusted: sw::delegate::trusted::trusted(t, role) };
        let args = sw::agents::adapter::hook_args("claude", &h).unwrap().unwrap();
        let s: Value = serde_json::from_str(&read(Path::new(&args[1]))).unwrap();
        let pre = s.at("hooks").arr("PreToolUse")[0].clone();
        assert!(pre.s("matcher").split('|').any(|m| m == "Bash"), "{pre}");
        let deny: Vec<String> = s.at("permissions").arr("deny").iter().map(|d| d.as_str().unwrap().to_string()).collect();
        let words: Vec<String> = pre.at("hooks")[0].s("command").split(' ').map(|x| x.trim_matches('\'').to_string()).collect();
        (Guard::from_args(&words), deny)
    };
    let no = |g: &(Guard, Vec<String>), f: &Path| { let no = g.0.forbidden(f); assert_eq!(no, closed(&g.1, f) , "the hook and the rules agree: {}", f.display()); no };
    let g = guard(&t, "agent");
    let note = sw::flow::task::note_file(&t);
    let (report, review) = (sw::research::report_folder(&t).join("report.md"), sw::flow::task::review_dir(&t).join("verdict.json"));
    let plan = sw::plan::plan_file(&t);
    for f in [&note, &report, &sw::temp::of(&t).join("x")] { assert!(!no(&g, f), "{}", f.display()); }
    for f in [&home.join("settings/config.json"), &note.with_file_name("task.json"), &review, &plan] { assert!(no(&g, f), "{}", f.display()); }
    // Its plan, while its rules ask for one.
    let mut planning = t.clone();
    planning.put("plan", json!({ "at": 1 }));
    assert!(!no(&guard(&planning, "agent"), &plan));
    // A reviewer: its review folder; one that compares attempts, its answer and the report.
    let r = guard(&t, "reviewer");
    assert!(!no(&r, &review) && no(&r, &note) && no(&r, &report));
    let mut comparing = t.clone();
    comparing.put("comparing", json!({ "pick": "reviewer" }));
    let c = guard(&comparing, "reviewer");
    assert!(!no(&c, &sw::attempts::compare::compare_dir(&t).join("comparison.json")) && !no(&c, &report));
}
