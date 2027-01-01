//! Report folders with files that are not text: the task still finishes, and its choices are reviewed.
use super::*;
use std::os::unix::fs::PermissionsExt;
use sw::store::reviews::recommendations::{evidence, fingerprint, matches_draft, publish};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\xff\xfe";
type Files<'a> = &'a [(&'a str, &'a [u8])];

fn folder(id: &str) -> PathBuf { sw::research::report_folder(&task(id)) }
fn save(id: &str, files: Files) {
    for (name, bytes) in files {
        let path = folder(id).join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
}
/// A task with one automatic choice and these files, taken to the end of its finish line.
fn finished(w: &World, files: Files) -> (Obj, PathBuf) {
    let (id, conversation) = start(w, true);
    ask(&id, Some("test-local"), Some(SUGGESTION));
    save(&id, files);
    (finish(w, &id, &conversation), conversation)
}
fn brief(w: &World) -> String { w.state().arr("briefs").last().unwrap().as_str().unwrap().to_string() }
fn taken(t: &Obj) -> Value { serde_json::from_str(&evidence(t).unwrap().unwrap()).unwrap() }
fn names(list: &[Value]) -> Vec<String> { list.iter().map(|f| f.t("file")).collect() }

#[test]
fn files_that_are_not_text_never_stop_the_review_of_the_choices() {
    let three: Files = &[("18-bilan-temps-chiffre.png", PNG), ("19-detail.png", PNG), ("20-total.png", PNG)];
    let cases: &[(Files, &[&str], &[&str])] = &[
        (three, &[], &["18-bilan-temps-chiffre.png", "19-detail.png", "20-total.png"]),
        (&[("a.png", PNG), ("notes.txt", b"Kept them.")], &["notes.txt"], &["a.png"]),
        (&[("a.png", PNG), ("report.md", b"Kept them.")], &["report.md"], &["a.png"]),
        (&[("report.md", b"Gard\xe9 tel quel.")], &[], &["report.md"]),
        (&[("report.md", b"Gard\xe9 tel quel."), ("notes.txt", b"Kept them.")], &["notes.txt"], &["report.md"]),
        (&[("a.csv", b"1;2"), ("a.pdf", b"%PDF-1.4\n%%EOF"), ("a.svg", b"<svg/>"), ("a.zip", b"PK\x03\x04\0"), ("b.md", b"Kept them.")], &["b.md"], &["a.pdf", "a.svg", "a.zip"]),
        (&[("captures/a.png", PNG), ("captures/log.txt", b"log"), ("report.md", b"Kept them.")], &["report.md"], &["captures/a.png"]),
        (&[], &[], &[]),
    ];
    for (files, reports, others) in cases {
        let w = world();
        let (t, _) = finished(&w, files);
        assert_eq!(t.s("stage"), "approval", "{others:?}: {}", t.at("failure"));
        assert!(t.at("review").b("pass") && matches_draft(&t, t.at("review")));
        let (all, brief) = (taken(&t), brief(&w));
        assert_eq!(names(all.arr("reports")), *reports);
        assert_eq!(names(all.arr("otherFiles")), *others);
        assert!(brief.contains(SUGGESTION), "the choices are always reviewed");
        for name in *others { assert!(brief.contains(&folder(t.s("id")).join(name).display().to_string()), "{name}: {brief}"); }
        assert!(!brief.contains("IHDR") && !brief.contains("tel quel"), "no copy of what is not text");
        assert_eq!(t.at("report").s("file"), reports.first().copied().unwrap_or(""));
    }
}

#[test]
fn an_empty_report_folder_is_reviewed_like_one_that_is_not_there() {
    let w = world();
    let (t, _) = finished(&w, &[]);
    assert!(!folder(t.s("id")).exists());
    std::fs::create_dir_all(folder(t.s("id"))).unwrap();
    assert!(matches_draft(&t, t.at("review")));
}

#[test]
fn a_picture_replaced_after_the_review_gets_a_new_review_at_the_same_commit() {
    let w = world();
    let (before, conversation) = finished(&w, &[("a.png", PNG)]);
    assert_eq!(before.s("stage"), "approval", "{}", before.at("failure"));
    let id = before.t("id");
    w.script(json!({ "worker": [{ "status": "working" }] }));
    sw::actions::talk::reply(&id, "Take the picture again.", "you").unwrap();
    settle(&id);
    sw::clock::set(Some(sw::clock::now()));
    save(&id, &[("a.png", b"\x89PNG\0another")]);
    finish(&w, &id, &conversation);
    sw::clock::advance(70_000);
    sw::housekeeping::housekeeping(&w.socket, sw::housekeeping::Force::Yes);
    let after = settle(&id);
    assert_eq!(after.s("stage"), "approval", "{}", after.at("failure"));
    assert_eq!((after.s("reviewedHead"), after.i("reviewRound")), (before.s("reviewedHead"), 2));
    assert_ne!(after.at("review").s("choiceFingerprint"), before.at("review").s("choiceFingerprint"));
}

#[test]
fn a_file_that_is_not_text_replaced_added_or_removed_ends_the_match() {
    let w = world();
    let (t, _) = finished(&w, &[("report.md", b"Kept them."), ("captures/a.png", PNG)]);
    let (id, same) = (t.s("id"), || matches_draft(&t, t.at("review")));
    assert!(same());
    save(id, &[("captures/a.png", b"\x89PNG\0another")]);
    assert!(!same(), "replaced");
    save(id, &[("captures/a.png", PNG), ("b.png", PNG)]);
    assert!(!same(), "added");
    std::fs::remove_file(folder(id).join("b.png")).unwrap();
    assert!(same());
    std::fs::remove_file(folder(id).join("captures/a.png")).unwrap();
    assert!(!same(), "removed");
}

#[test]
fn a_verdict_from_before_the_other_files_were_named_still_holds() {
    let w = world();
    let (t, _) = finished(&w, &[("report.md", b"Kept them."), ("a.png", PNG)]);
    let old = json!({ "recommendations": t.at("autoRecommendations"), "recordedChoices": t.arr("choix"), "reports": [{ "file": "report.md", "text": "Kept them." }] }).to_string();
    let (digest, _) = publish(&t, &old, String::new).unwrap();
    assert_eq!(digest, fingerprint(&old));
    let verdict = json!({ "choiceFingerprint": digest });
    assert!(matches_draft(&t, &verdict));
    save(t.s("id"), &[("report.md", b"Removed them.")]);
    assert!(!matches_draft(&t, &verdict));
}

#[test]
fn a_report_that_cannot_be_read_is_still_an_error_and_never_a_brief() {
    for (name, stops) in [("report.md", true), ("notes.txt", true), ("a.png", false)] {
        let w = world();
        let (id, conversation) = start(&w, true);
        ask(&id, Some("test-local"), Some(SUGGESTION));
        save(&id, &[(name, b"Kept them.")]);
        let path = folder(&id).join(name);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        let t = finish(&w, &id, &conversation);
        if !stops {
            assert_eq!(t.s("stage"), "approval", "{}", t.at("failure"));
            assert_eq!(taken(&t).arr("otherFiles")[0].at("unreadable"), &json!(true));
            continue;
        }
        let why = format!("Could not read {name} for the automatic choice review");
        assert_eq!(t.s("stage"), "failed");
        assert!(text(t.at("failure")).contains(&why), "{}", t.at("failure"));
        assert!(w.state().arr("briefs").is_empty(), "the reviewer never judges an error message");
        let ch = sw::store::settings::lookup::work(Some(&t));
        let brief = sw::finish::review_brief::review_brief(&t, &sw::finish::review_brief::Brief { text: "Done.", change: None, to_land: false, ch: &ch, earlier: None, check: "", since: None });
        assert!(brief.err().unwrap().msg.contains(&why));
    }
}
