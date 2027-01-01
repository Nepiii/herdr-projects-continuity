//! The exact automatic choices and report text covered by a review.
use crate::clock::now;
use crate::err::Res;
use crate::json::*;
use crate::research::report_folder;
use crate::store::files::{dir_of, read_json, with_lock_wait, write_atomic};
use crate::store::reviews::report_files::{report_files, reports_before};
use crate::store::tasks::Task;
use std::path::{Path, PathBuf};

pub const DECISIONS: &str = "autoRecommendations";
pub const FINGERPRINT: &str = "choiceFingerprint";
pub const SNAPSHOTS: &str = "reviewed-choices";
const MANIFEST: &str = ".choices.json";
/// The files of the report folder that are not text. A snapshot without this key was taken before it existed.
const OTHERS: &str = "otherFiles";

pub fn snapshot_folder(id: &str) -> PathBuf { dir_of(id).join(SNAPSHOTS) }

/// Take one snapshot for both the reviewer's brief and its verdict.
pub fn evidence(t: &Task) -> Res<Option<String>> {
    if t.arr(DECISIONS).is_empty() { return Ok(None); }
    let files = report_files(&report_folder(t))?;
    let mut all = snapshot_of(t, files.reports);
    all[OTHERS] = Value::Array(files.others);
    Ok(Some(all.to_string()))
}
fn snapshot_of(t: &Task, reports: Vec<Value>) -> Value {
    json!({ "recommendations": t.at(DECISIONS), "recordedChoices": t.arr("choix"), "reports": reports })
}

pub fn fingerprint(evidence: &str) -> String { sha1_smol::Sha1::from(evidence).digest().to_string() }

/// Save the copy that was in the review brief. A completed snapshot is never replaced.
pub fn publish(t: &Task, evidence: &str, base: impl FnOnce() -> String) -> Res<(String, Value)> {
    let id = t.s("id");
    let digest = fingerprint(evidence);
    let path = format!("{SNAPSHOTS}/{digest}");
    let dir = snapshot_folder(id).join(&digest);
    let manifest = dir.join(MANIFEST);
    let snapshot: Value = serde_json::from_str(evidence)?;
    let reports = snapshot.arr("reports");
    with_lock_wait(&format!("reviewed-choices:{id}"), 10000, || {
        if manifest.is_file() { return Ok(()); }
        for report in reports {
            let name = report.s("file");
            if name.starts_with('.') || Path::new(name).file_name().and_then(|p| p.to_str()) != Some(name) {
                crate::fail!("Invalid report filename for the automatic choice review");
            }
            write_atomic(&dir.join(name), report.s("text").as_bytes())?;
        }
        write_atomic(&manifest, evidence.as_bytes())
    })?;
    let report = reports.first().map(|doc| {
        let file = doc.s("file");
        let base = base();
        let link = if base.is_empty() { dir.join(file).display().to_string() } else { format!("{base}/{path}/{}", crate::util::url_encode(file)) };
        json!({ "file": file, "link": link, "at": now() })
    }).unwrap_or(Value::Null);
    Ok((digest, report))
}

/// A verdict covers its saved snapshot, independently of the editable draft.
pub fn covers(t: &Task, verdict: &Value) -> bool {
    let digest = verdict.s(FINGERPRINT);
    if digest.is_empty() { return t.arr(DECISIONS).is_empty(); }
    digest.len() == 40 && digest.bytes().all(|c| c.is_ascii_hexdigit())
        && snapshot_folder(t.s("id")).join(digest).join(MANIFEST).is_file()
}

/// Only a new finish can reuse a verdict for the draft it is about to submit. A snapshot from before `otherFiles` is
/// compared as it was taken, so that its verdict still holds.
pub fn matches_draft(t: &Task, verdict: &Value) -> bool {
    if !covers(t, verdict) { return false; }
    let digest = verdict.s(FINGERPRINT);
    if digest.is_empty() || t.arr(DECISIONS).is_empty() { return digest.is_empty() && t.arr(DECISIONS).is_empty(); }
    let before = read_json(&snapshot_folder(t.s("id")).join(digest).join(MANIFEST)).is_some_and(|saved| !saved.has(OTHERS));
    let draft = if before { reports_before(&report_folder(t)).map(|reports| snapshot_of(t, reports).to_string()) } else { evidence(t).map(Option::unwrap_or_default) };
    draft.is_ok_and(|draft| fingerprint(&draft) == digest)
}

pub fn require_covered(t: &Task) -> Res<()> {
    if !covers(t, t.at("review")) {
        crate::fail!("{}: its reviewed automatic choices snapshot is missing. Have the task reviewed again before approving.", t.s("id"));
    }
    Ok(())
}
