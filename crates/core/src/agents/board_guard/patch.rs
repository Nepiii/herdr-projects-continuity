//! The files a patch of Codex's edit tool (`apply_patch`) writes: those its headers name.
use super::Guard;
use std::path::{Path, PathBuf};

pub const NAME: &str = "apply_patch";
const UPDATE: &str = "*** Update File: ";
const HEADERS: [&str; 4] = ["*** Add File: ", UPDATE, "*** Delete File: ", "*** Move to: "];

/// The first file a patch names that may not be written.
pub fn first_forbidden(patch: &str, cwd: Option<&Path>, guard: &Guard) -> Option<PathBuf> {
    let mut update = false;
    for l in patch.lines() {
        // In an update a line that starts with a space is text of the file; elsewhere a header may be indented.
        let Some((h, f)) = HEADERS.iter().find_map(|h| if update { l } else { l.trim_start() }.strip_prefix(h).map(|f| (*h, f.trim()))) else { continue };
        if h != HEADERS[3] { update = h == UPDATE; }
        let file = match cwd { Some(c) => c.join(f), None => PathBuf::from(f) };
        if file.is_absolute() && guard.forbidden(&file) { return Some(file); }
    }
    None
}
