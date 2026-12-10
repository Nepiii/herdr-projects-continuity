//! The rule of a proof of an earlier commit, on plain git (proof_at.rs): kept after a merge of main that changes no file
//! of the branch, stale once one changed between the commit and the head, whatever its path, and in doubt.
use crate::common::*;
use std::path::Path;
use sw::proof_at::holds;

struct Repo { root: std::path::PathBuf, _w: World }
impl Repo {
    fn g(&self, a: &[&str]) -> String { git(&self.root, a).trim().to_string() }
    fn commit(&self, f: &str, t: &str) -> String {
        let p = self.root.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
        self.g(&["add", "-A"]);
        self.g(&["commit", "-qm", f]);
        self.g(&["rev-parse", "HEAD"])
    }
    /// main gets `f`, then is merged into the branch `work`: main's commit and the merge.
    fn main_gets(&self, f: &str, t: &str) -> (String, String) {
        self.g(&["checkout", "-q", "main"]);
        let m = self.commit(f, t);
        self.g(&["checkout", "-q", "work"]);
        self.g(&["merge", "-q", "--no-edit", "main"]);
        (m, self.g(&["rev-parse", "HEAD"]))
    }
}
fn repo(branch_file: &str) -> (Repo, String) {
    let w = world();
    let r = Repo { root: w.root.clone(), _w: w };
    r.g(&["branch", "-M", "main"]);
    r.commit(branch_file, &(1..20).map(|i| format!("line {i}\n")).collect::<String>());
    r.g(&["checkout", "-qb", "work"]);
    let v = r.commit(branch_file, &format!("TASK\n{}", (2..20).map(|i| format!("line {i}\n")).collect::<String>()));
    (r, v)
}

#[test]
fn a_merge_of_main_that_changes_no_file_of_the_branch_keeps_the_proof() {
    for f in ["f.txt", "sous dossier/a b.txt", " lead.txt", "trail.txt "] {
        let (r, v) = repo(f);
        let (main, merged) = r.main_gets("other dir/x y.txt", "x\n");
        assert_eq!(holds(&r.root, &v, &merged, &main), Ok(()), "{f:?}");
        assert_eq!(holds(&r.root, &v, &v, ""), Ok(()), "{f:?}: the very commit");
    }
}

#[test]
fn main_changing_a_file_of_the_branch_makes_the_proof_stale_whatever_its_path() {
    for f in ["f.txt", "sous dossier/a b.txt", " lead.txt", "trail.txt ", "a\tb.txt"] {
        let (r, v) = repo(f);
        let last = format!("TASK\n{}MAIN\n", (2..19).map(|i| format!("line {i}\n")).collect::<String>());
        r.g(&["checkout", "-q", "main"]);
        std::fs::write(r.root.join(f), (1..19).map(|i| format!("line {i}\n")).collect::<String>() + "MAIN\n").unwrap();
        r.g(&["commit", "-qam", "main"]);
        let main = r.g(&["rev-parse", "HEAD"]);
        r.g(&["checkout", "-q", "work"]);
        r.g(&["merge", "-q", "--no-edit", "main"]);
        let merged = r.g(&["rev-parse", "HEAD"]);
        assert_eq!(std::fs::read_to_string(r.root.join(f)).unwrap(), last, "{f:?}: merged without a conflict");
        let e = holds(&r.root, &v, &merged, &main).unwrap_err();
        assert!(e.contains(f), "{f:?}: {e}");
    }
}

#[test]
fn two_merges_are_compared_from_the_proven_commit_never_from_the_one_between() {
    let (r, v) = repo("f.txt");
    // the first merge changes the branch's file, the second does not: from the head between, nothing of the branch moved
    r.g(&["checkout", "-q", "main"]);
    std::fs::write(r.root.join("f.txt"), (1..19).map(|i| format!("line {i}\n")).collect::<String>() + "MAIN\n").unwrap();
    r.g(&["commit", "-qam", "main"]);
    r.g(&["checkout", "-q", "work"]);
    r.g(&["merge", "-q", "--no-edit", "main"]);
    let between = r.g(&["rev-parse", "HEAD"]);
    let (main, second) = r.main_gets("other.txt", "x\n");
    assert_eq!(holds(&r.root, &between, &second, &main), Ok(()), "from the head between it would be kept");
    assert!(holds(&r.root, &v, &second, &main).unwrap_err().contains("f.txt"), "from V it is stale");
}

#[test]
fn commits_of_the_branch_that_leave_its_files_as_at_v_keep_the_proof() {
    // what is compared is the content of the files, not the number of commits
    let (r, v) = repo("f.txt");
    r.g(&["commit", "-q", "--allow-empty", "-m", "empty"]);
    let empty = r.g(&["rev-parse", "HEAD"]);
    let main = r.g(&["rev-parse", "main"]);
    assert_eq!(holds(&r.root, &v, &empty, &main), Ok(()), "an empty commit");
    let at_v = std::fs::read_to_string(r.root.join("f.txt")).unwrap();
    r.commit("f.txt", "changed\n");
    let back = r.commit("f.txt", &at_v);
    assert_eq!(holds(&r.root, &v, &back, &main), Ok(()), "a change, then its revert");
}

#[test]
fn a_change_of_the_branch_since_or_anything_git_cannot_say_makes_it_stale() {
    let (r, v) = repo("f.txt");
    let main = r.g(&["rev-parse", "main"]);
    let more = r.commit("f.txt", "2\n");
    assert!(holds(&r.root, &v, &more, &main).unwrap_err().contains("f.txt"), "a file of the branch changed by the branch");
    let added = r.commit("new.txt", "n\n");
    assert!(holds(&r.root, &more, &added, &main).unwrap_err().contains("new.txt"), "a file the branch added since was not proven");
    assert!(holds(&r.root, &added, &v, &main).is_err(), "not under the head");
    assert!(holds(&r.root, &v, &added, "").is_err(), "where it lands is not known");
    assert!(holds(&r.root, &v, &added, "no-such-ref").is_err(), "a merge-base git cannot give");
    assert!(holds(Path::new("/nonexistent"), &v, &added, &main).is_err(), "no repo");
    assert!(holds(&r.root, "", &added, &main).is_err(), "no commit");
}

#[test]
fn review_branch_scope_is_the_diff_at_v() {
    // PRJ-76's reviewer: two merges of main with nothing in common keep it; a file the branch adds between them is a
    // change of the branch since V, never proven: stale
    let (r, v) = repo("sous dossier/a b.txt");
    r.main_gets("first.txt", "1\n");
    let (main, kept) = r.main_gets("second.txt", "2\n");
    let base = r.g(&["merge-base", "main", &v]);
    assert_eq!(r.g(&["diff", "--name-only", &base, &v]), "sous dossier/a b.txt");
    assert_eq!(holds(&r.root, &v, &kept, &main), Ok(()), "main's changes to other files only");
    r.commit("added-after-v.txt", "n\n");
    let (main, head) = r.main_gets("third.txt", "3\n");
    assert!(holds(&r.root, &v, &head, &main).unwrap_err().contains("added-after-v.txt"));
}

#[test]
fn review_git_paths_compare_without_utf8_replacement() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    // two paths git keeps apart: the branch's holds the bytes EF BF BD, main's a lone FF at the same place. Built in an
    // index of its own: a name that is not UTF-8 need not be a file on this disk.
    let (r, base) = { let (r, _) = repo("f.txt"); let b = r.g(&["rev-parse", "main"]); (r, b) };
    let index = r.root.join(".git/proof-index");
    let run = |args: &[&OsStr]| { let o = std::process::Command::new("git").args(args).env("GIT_INDEX_FILE", &index).current_dir(&r.root).output().unwrap(); assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr)); String::from_utf8(o.stdout).unwrap().trim().to_string() };
    let s = |x: &str| OsStr::new(x).to_os_string();
    let blob = r.g(&["hash-object", "-w", "--stdin"]);
    // a commit on top of `on`, with `path` added, and `parents`
    let with = |on: &str, path: &[u8], parents: &[&str]| {
        run(&[&s("read-tree"), &s(on)]);
        run(&[&s("update-index"), &s("--add"), &s("--cacheinfo"), OsStr::from_bytes(&[format!("100644,{blob},").as_bytes(), path].concat())]);
        let tree = run(&[&s("write-tree")]);
        let mut a = vec![s("commit-tree"), s(&tree), s("-m"), s("c")];
        for p in parents { a.extend([s("-p"), s(p)]); }
        run(&a.iter().map(|x| x.as_os_str()).collect::<Vec<_>>())
    };
    let v = with("work", b"x\xEF\xBF\xBDy.txt", &[&r.g(&["rev-parse", "work"])]);
    let main = with(&base, b"x\xFFy.txt", &[&base]);
    let merged = { let t = with(&v, b"x\xFFy.txt", &[&v, &main]); t };
    let raw = |a: &str, b: &str| std::process::Command::new("git").args(["diff", "--name-only", "-z", a, b]).current_dir(&r.root).output().unwrap().stdout;
    assert_eq!(raw(&v, &merged), b"x\xFFy.txt\0", "git: the branch's path is not in V..H");
    assert_eq!(holds(&r.root, &v, &merged, &main), Ok(()), "main's file is no file of the branch");
}
