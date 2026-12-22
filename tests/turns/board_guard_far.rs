//! The guard of the board's own folder and a read-only mount of a distant file system (board_guard/mounts.rs), where a
//! look may wait for the network: nothing on it is looked at, reading it passes, and a write that goes through it is
//! refused, wherever a link there leads. The disk these tests give the guard notes each look.
use crate::common;
use common::*;
use serde_json::json;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use sw::agents::board_guard::mounts::Mounts;
use sw::agents::board_guard::place::{Disk, Places, System};
use sw::agents::board_guard::{decision_in, Guard};
use sw::json::*;

type Looks = Rc<RefCell<Vec<(char, PathBuf)>>>;
struct Noted(Looks);
impl Disk for Noted {
    fn link(&self, p: &Path) -> Option<PathBuf> { self.0.borrow_mut().push(('l', p.into())); System.link(p) }
    fn folder(&self, p: &Path) -> bool { self.0.borrow_mut().push(('d', p.into())); System.folder(p) }
    fn names(&self, p: &Path) -> Option<Vec<String>> { self.0.borrow_mut().push(('n', p.into())); System.names(p) }
}
/// A home with a board, a work folder and `drive/far`, which the list of mounts says is Google Drive.
struct Far { _w: World, home: PathBuf, guard: Guard, looks: Looks }
fn mount(id: u32, parent: u32, at: &Path, options: &str, kind: &str) -> String { format!("{id} {parent} 0:{id} / {} {options},relatime shared:1 - {kind} gdrive: {options}\n", at.display().to_string().replace(' ', "\\040")) }
impl Far {
    fn new() -> Far { Far::with("ro,nosuid", "fuse.rclone", |_| String::new()) }
    fn with(options: &str, kind: &str, more: impl Fn(&Path) -> String) -> Far {
        let w = world();
        let home = w.base.canonicalize().unwrap().join("ho me");
        let list = mount(1, 0, Path::new("/"), "rw", "ext4") + &mount(5, 1, &home.join("drive/far"), options, kind) + &more(&home);
        for d in [".herdr-projects/data/tasks/r/1", "w/dir", "drive/far/a/b"] { std::fs::create_dir_all(home.join(d)).unwrap(); }
        for f in [".herdr-projects/data/task.json", "w/in.txt", "drive/far/a/doc.pdf"] { std::fs::write(home.join(f), "a\n").unwrap(); }
        let link = |to: &str, at: &str| std::os::unix::fs::symlink(home.join(to), home.join(at)).unwrap();
        link(".herdr-projects", "drive/far/a/board"); link("drive/far/a", "w/lien"); link("drive/far", "w/top"); link(".herdr-projects", "w/board");
        let looks = Looks::default();
        let guard = Guard::on(&[home.join(".herdr-projects")], &[home.join(".herdr-projects/data/tasks/r/1/closing-note.md")], Places::new(Mounts::read(&list), Box::new(Noted(looks.clone()))));
        Far { _w: w, home, guard, looks }
    }
    fn why(&self, cmd: &str, cwd: &str) -> Option<String> {
        let input = json!({ "tool_name": "Bash", "cwd": self.home.join(cwd).display().to_string(), "tool_input": { "command": cmd } });
        decision_in(&input, &self.guard, &|k| (k == "HOME").then(|| self.home.display().to_string())).map(|d| d.at("hookSpecificOutput").s("permissionDecisionReason").to_string())
    }
    fn refused(&self, cmd: &str) -> bool { self.why(cmd, "w").is_some() }
    /// What was looked at on the mount.
    fn far_looks(&self) -> Vec<(char, PathBuf)> { self.looks.borrow().iter().filter(|(_, p)| p.starts_with(self.home.join("drive/far"))).cloned().collect() }
}
/// Commands that read the mount, or write elsewhere what they read there.
const READS: &[&str] = &[
    "ls ~/drive/far/a", "ls -la ~/drive/far/a/*.pdf 2>/dev/null | head -5", "find ~/drive/far -name '*.pdf' 2>/dev/null | sort > list.txt", "cat ~/drive/far/a/doc.pdf > out.pdf", "cp ~/drive/far/a/doc.pdf .", "cp ~/drive/far/a/*.pdf dir/", "cp ~/w/lien/doc.pdf ./copy.pdf", "cp -r ~/drive/far/a/. dir",
    "cd ~/drive/far/a && ls *.pdf && cat doc.pdf > ~/w/out.txt", "cd ~/drive/far/a; cd ~/w; echo x > out.txt", "for f in ~/drive/far/a/*.pdf; do pdftotext \"$f\" - > \"dir/$(basename \"$f\").txt\"; done", "find ~/drive/far/a -name '*.pdf' -exec cp {} dir/ \\;", "ls ~/drive/far/a/*.pdf | xargs -I{} cp {} dir/",
    "D=~/drive/far/a; test -d \"$D\" && wc -c \"$D\"/* | tee sizes.txt", "echo x > ~/drive/far/../../w/out.txt", "mkdir -p ~/drive/far", "ls lien/ top/a", "grep -rl x ~/drive/far/a ~/w/lien > found.txt",
    // Its times or its size are read.
    "touch -r ~/drive/far/a/doc.pdf in.txt", "touch -cr ~/drive/far/a/doc.pdf in.txt", "touch --reference ~/drive/far/a/doc.pdf in.txt", "truncate -r ~/drive/far/a/doc.pdf in.txt",
    // A link to the mount is made, replaced and taken away where it is itself.
    "ln -s ~/drive/far/a neuf", "ln -s ~/drive/far/a neuf && ls neuf/ && rm neuf", "ln -sfn ~/drive/far/a/b lien", "ln --force -s ~/drive/far/a neuf", "ln --symbolic --no-dereference --force ~/drive/far/a lien", "ln -s -S .old ~/drive/far/a neuf", "rm lien", "mv lien autre", "unlink ~/w/lien", "ln -s ~/drive/far/a/*.pdf dir/",
];
/// Writes that go through the mount: a link there may lead into the board's folder, and one of these does.
const WRITES: &[&str] = &[
    "echo x > ~/drive/far/a/board/data/task.json", "echo x > ~/drive/far/a/x", "tee ~/drive/far/a/x < in.txt", "cp in.txt ~/drive/far/a/board/", "cp in.txt ~/drive/far", "rm ~/drive/far/a/board/data/task.json", "sed -i s/a/b/ ~/drive/far/a/board/data/task.json", "echo x > ~/drive/far/*/board/data/task.json",
    "cd ~/drive/far/a/board && echo x > data/task.json", "cd ~/drive/far/a && cd board/data && rm task.json",
    // Through a local link, and out of the mount with `..`.
    "echo x > lien/board/data/task.json", "echo x > top/a/x", "cd lien; echo x > board/a", "rm lien/board/data/task.json", "echo x > ~/drive/far/a/board/../w/out.txt", "echo x > ~/drive/far/a/../../../.herdr-projects/a", "echo x > ~/drive/far/a/board/data/../a", "echo x > lien/../../../w/out.txt", "ln -sf in.txt lien",
    // What another command says of it.
    "ls ~/drive/far/a/board/data/task.json | xargs rm", "find ~/drive/far/a/board/data -name task.json -delete", "find ~/drive/far/a/board/data -name task.json | while read -r f; do echo x > \"$f\"; done",
    // A way there made in the same line.
    "ln -s ~/drive/far/a neuf && echo x > neuf/board/data/task.json", "ln -s ~/drive/far/a/board/ dir/ && echo x > dir/board/a", "ln -s ~/drive/far/a/board dir && cd dir/board && echo x > a", "ln -s ~/drive/far/a/* dir/ && echo x > dir/board/a", "mv lien autre && echo x > autre/board/a", "ln -s ~/drive/far/a un; ln -s un deux; echo x > deux/board/a",
    // A hard link is the file itself, and nothing tells it later; a pattern may name the board's folder beside the mount.
    "ln ~/drive/far/a/board/data/task.json dur", "ln -f lien/board/data/task.json dur", "ln -t dir ~/drive/far/a/board/data/task.json", "ln -S -s ~/drive/far/a/board/data/task.json dur", "ln --suffix -s ~/drive/far/a/board/data/task.json dur", "ln -- ~/drive/far/a/x -s", "ln ~/w/*/data/task.json out", "ln -s ~/w/*/data/task.json dir", "mv ~/w/*/data/task.json dir", "ln -s -S -n in.txt lien",
    // Written, though `-r` stands before it.
    "touch -d -r ~/drive/far/a/x", "touch -dr ~/drive/far/a/x", "touch -r in.txt ~/drive/far/a/x", "touch -rbar ~/drive/far/a/x", "touch -- -r ~/drive/far/a/x", "touch -r ~/w/*/data/task.json in.txt", "touch -r ~/.herdr-projects/data/task.json in.txt",
    // The board's folder itself, as before.
    "echo x > board/a", "echo x > ~/drive/far/../../.herdr-projects/a", "echo x > ~/drive/../.herdr-projects/a", "ln -s ~/.herdr-projects/data neuf", "ln -s ~/drive/far/a/../../../.herdr-projects/data neuf", "ls ~/drive/far; echo x > ~/.herdr-projects/a",
];

#[test]
fn nothing_on_a_read_only_distant_mount_is_looked_at_and_a_write_through_it_is_refused() {
    let f = Far::new();
    let refused: Vec<_> = READS.iter().filter(|c| f.refused(c)).collect();
    let passed: Vec<_> = WRITES.iter().filter(|c| !f.refused(c)).collect();
    assert!(refused.is_empty() && passed.is_empty(), "should pass: {refused:#?}\nshould be refused: {passed:#?}");
    // The folder the command runs in may be there too.
    for (cwd, c, no) in [("drive/far/a", "ls; cat doc.pdf > ~/w/out.txt", false), ("drive/far/a", "echo x > board/a", true), ("drive/far", "ls a > /dev/null", false), ("w/lien", "ls *", false), ("w/lien", "echo x > x", true)] { assert_eq!(f.why(c, cwd).is_some(), no, "{cwd}: {c}"); }
    assert_eq!(f.far_looks(), []);
    // It says who refuses, and what it does not look at.
    let why = f.why("echo x > ~/drive/far/a/x", "w").unwrap();
    assert!(why.contains("wait-guard") && why.contains(&format!("{}", f.home.join("drive/far/a/x").display())) && why.contains("distant"), "{why}");
    let board = f.why("echo x > ~/.herdr-projects/a", "w").unwrap();
    assert!(board.contains("the board's own folder"), "{board}");
}

#[test]
fn each_name_on_the_way_is_looked_up_once_per_call() {
    let f = Far::new();
    f.why("true", "w");
    f.looks.borrow_mut().clear();
    assert!(!f.refused("cd ~/w/dir; for i in a b c; do echo x > ~/w/dir/$i; echo x > ../dir/$i; done; ls ~/w/dir ~/w/dir/a"));
    let mut links: Vec<PathBuf> = f.looks.borrow().iter().filter(|l| l.0 == 'l').map(|l| l.1.clone()).collect();
    let n = links.len();
    links.sort(); links.dedup();
    assert!(n > 0 && n == links.len(), "{:?}", f.looks.borrow());
    // The next call sees the disk as it is then.
    std::os::unix::fs::symlink(f.home.join(".herdr-projects"), f.home.join("w/dir/a")).unwrap();
    assert!(f.refused("echo x > ~/w/dir/a/x"));
}

#[test]
fn every_other_mount_is_looked_at_as_before() {
    // One that may be written, a local one, one that holds the board's folder, one covered by a local one.
    let covered = |h: &Path| mount(6, 5, &h.join("drive/far"), "rw", "tmpfs");
    let inside = |h: &Path| mount(6, 5, &h.join("drive/far/a"), "rw", "tmpfs");
    let none = |_: &Path| String::new();
    let kinds: [(&str, &str, &dyn Fn(&Path) -> String); 4] = [("rw", "fuse.rclone", &none), ("ro", "ext4", &none), ("ro", "fuse.rclone", &covered), ("ro", "nfs4", &inside)];
    for (options, kind, more) in kinds {
        let f = Far::with(options, kind, more); // one at a time: a world waits for the one before to end
        assert!(f.refused("echo x > ~/drive/far/a/board/a") && f.refused("echo x > lien/board/a") && !f.refused("echo x > ~/drive/far/a/x"));
        assert!(!f.far_looks().is_empty());
    }
    let over = |h: &Path| mount(7, 1, h, "ro", "nfs4") + &mount(8, 7, &h.join("w"), "rw", "ext4");
    let f = Far::with("rw", "ext4", over);
    assert!(f.refused("echo x > ~/.herdr-projects/a") && f.refused("echo x > board/a") && !f.refused("echo x > out.txt") && !f.refused("echo x > ~/.herdr-projects/data/tasks/r/1/closing-note.md"));
}
