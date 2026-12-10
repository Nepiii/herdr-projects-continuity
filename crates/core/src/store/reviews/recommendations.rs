//! The exact automatic choices and report text covered by a review.
use crate::clock::now;
use crate::err::{Error, Res};
use crate::json::*;
use crate::research::{report_folder, report_sources};
use crate::store::files::{dir_of, with_lock_wait, write_atomic};
use crate::store::tasks::Task;
use std::path::{Path, PathBuf};

pub const DECISIONS: &str = "autoRecommendations";
pub const FINGERPRINT: &str = "choiceFingerprint";
pub const SNAPSHOTS: &str = "reviewed-choices";
const MANIFEST: &str = ".choices.json";

pub fn snapshot_folder(id: &str) -> PathBuf { dir_of(id).join(SNAPSHOTS) }

/// Take one snapshot for both the reviewer's brief and its verdict.
pub fn evidence(t: &Task) -> Res<Option<String>> {
    if t.arr(DECISIONS).is_empty() { return Ok(None); }
    let folder = report_folder(t);
    let sources = report_sources(&folder)
        .map_err(|e| Error::new(format!("Could not list report files for the automatic choice review: {e}")))?;
    let mut reports = Vec::new();
    for file in sources {
        let text = std::fs::read_to_string(folder.join(&file))
            .map_err(|e| Error::new(format!("Could not read {file} for the automatic choice review: {e}")))?;
        reports.push(json!({ "file": file, "text": text }));
    }
    Ok(Some(json!({
        "recommendations": t.at(DECISIONS),
        "recordedChoices": t.arr("choix"),
        "reports": reports,
    }).to_string()))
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

/// Only a new finish can reuse a verdict for the draft it is about to submit.
pub fn matches_draft(t: &Task, verdict: &Value) -> bool {
    covers(t, verdict) && match evidence(t) {
        Ok(Some(e)) => verdict.s(FINGERPRINT) == fingerprint(&e),
        Ok(None) => !verdict.b(FINGERPRINT),
        Err(_) => false,
    }
}

pub fn require_covered(t: &Task) -> Res<()> {
    if !covers(t, t.at("review")) {
        crate::fail!("{}: its reviewed automatic choices snapshot is missing. Have the task reviewed again before approving.", t.s("id"));
    }
    Ok(())
}
