//! The system banner, the board's first lines: one per incident of every machine shown (a usage limit that stopped
//! tasks, a health check of yours failing for more than an hour), in the words of shown/banner.rs. None while there is
//! no incident, so the board is as it was. The web board shows the same lines (webui/model/list.rs).
use crate::board::state::State;
use crate::json::*;
use crate::shown::banner::{health_lines, limit_lines};
use crate::shown::ink::{Ink, Inked};

/// The incidents in view, each one line of words: this machine's, another's, or every machine's, as the list shows.
pub fn incidents(s: &State) -> Vec<Inked> {
    use crate::board::update::{heads::label, remotes::others};
    let mut rows: Vec<&Obj> = vec![];
    let mut health: Vec<(String, Vec<Value>)> = vec![];
    if s.scope.is_empty() || s.scope == "*" { rows.extend(s.data.items.iter().map(|r| &**r)); health.push((label(s, ""), s.data.health.clone())); }
    for m in others(s).into_iter().filter(|m| s.scope == "*" || s.scope == m.machine.label) {
        rows.extend(m.items.iter().map(|r| &**r));
        health.push((label(s, &m.machine.label), m.health.clone()));
    }
    if s.archive_view { return vec![]; }
    limit_lines(&rows, s.now).into_iter().chain(health_lines(&health)).collect()
}
/// The banner as the terminal draws it: each incident on one line, cut to the width, in at most `fit` lines (the list
/// keeps its rows). Where they do not all fit, the last line says how many more there are: none is lost unsaid.
pub fn banner_lines(s: &State, width: usize, fit: usize) -> Vec<Inked> {
    let all = incidents(s);
    let n = all.len();
    let shown = if n <= fit { n } else { fit.saturating_sub(1) };
    let mut out: Vec<Inked> = all.into_iter().take(shown).map(|l| Inked::plain(" ").add(l).cut(width)).collect();
    if shown < n && fit > 0 { out.push(Inked::plain(" ").add(Inked::of(format!("and {} more incident{} (the web board shows them all, or a taller window)", n - shown, if n - shown == 1 { "" } else { "s" }), Ink::Muted)).cut(width)); }
    out
}
