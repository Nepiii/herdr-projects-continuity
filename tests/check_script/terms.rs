//! [real programs] What the check remembers holds the private list of confidential terms (docs/publishable.md): it is
//! outside the folder, so a list added or changed runs the check again, and its absence says nothing.
use crate::check_script::Bench;

#[test]
fn real_programs_a_changed_list_of_terms_runs_the_check_again() {
    let b = Bench::new("terms");
    let proj = b.base.join("proj");
    b.stub("cargo", "exit 0");
    std::fs::create_dir_all(proj.join("target/quick")).unwrap();
    std::fs::copy(b.base.join("bin/cargo"), proj.join("target/quick/herdr-projects")).unwrap();
    std::fs::write(proj.join(".gitignore"), "target\n").unwrap();
    std::fs::write(proj.join("scripts/run-tests.sh"), "exit 0\n").unwrap();
    // an index to copy: without one the code's stamp is not known
    let o = std::process::Command::new("git").args(["add", "-A"]).current_dir(&proj).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
    assert!(o.status.success());
    let list = b.base.join("terms.txt");
    let env = [("HERDR_PROJECTS_TERMS", list.to_str().unwrap())];
    let run = || { let (code, out, err) = b.run(&["scripts/check.sh", "--all"], &env); assert_eq!(code, 0, "{out}{err}"); (out, err) };
    let (out, err) = run();
    assert!(out.contains("The check passed") && err.is_empty(), "no list: it runs, and says nothing of it\n{out}{err}");
    assert!(run().0.contains("already passed"));
    for (what, text) in [("a list added", "zorblax\n"), ("a list changed", "zorblax\nblue moon\n")] {
        std::fs::write(&list, text).unwrap();
        assert!(run().0.contains("The check passed"), "{what}: it runs again");
        assert!(run().0.contains("already passed"), "{what}: then it is known");
    }
    // taken away: as at the start, with no list, which passed then
    std::fs::remove_file(&list).unwrap();
    assert!(run().0.contains("already passed"));
}
