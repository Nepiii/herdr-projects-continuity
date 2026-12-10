//! A project's brief on its row (docs/project-brief.md): after its name, dimmed as its key is, `due 06/12 · 18 working
//! days left · 3/6 deliverables · next: DEMO-16 …`, the deadline part in the warning's yellow when it is past or within
//! 5 working days; `brief unreadable` for a file not in the brief's format. A repo with no brief: nothing, its row as
//! before. Another machine's repo reads the brief that machine sent (remote.rs), its days counted here.
use crate::board::state::State;
use crate::brief::Brief;
use crate::shown::ink::{Ink, Inked};

/// The brief of the project a heading stands for (`head:repo\t<host>\t<repo>`), as read here or sent by its machine.
pub fn of(s: &State, id: &str) -> Option<Brief> {
    let mut parts = id.split('\t');
    let (Some(_), Some(host), Some(repo)) = (parts.next(), parts.next(), parts.next()) else { return None };
    let v = if host.is_empty() { s.data.briefs.get(repo) } else { s.remotes.get(host).and_then(|m| m.briefs.get(repo)) }?;
    Some(Brief::read_json(v))
}
/// Its words after the project's name: nothing where it has no brief, or one that says none of it.
pub fn words(s: &State, id: &str) -> Inked {
    let Some(b) = of(s, id) else { return Inked::new() };
    let today = crate::brief::days::today();
    let mut out = Inked::new();
    for (w, warn) in crate::brief::words::row(&b, today) {
        out = out.add(Inked::of(" · ", Ink::Muted)).add(Inked::of(w, if warn { Ink::Yellow } else { Ink::Muted }));
    }
    out
}
