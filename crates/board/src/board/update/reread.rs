//! The filter To reread: the tasks, done and archived ones too, with choices their agents took that nobody reread yet
//! (actions/reread.rs), each choice whole under its task's row. You answer with `herdr-projects choix`.
use super::shows::REREAD;
use crate::actions::reread::{line, of};
use crate::board::state::{Rec, State};
use crate::json::*;
use crate::shown::ink::{Ink, Inked};

/// The filter shows (not in the archive, which has no filter).
pub fn on(s: &State) -> bool { s.show == REREAD && !s.archive_view }
pub fn keeps(r: &Obj) -> bool { !of(r).is_empty() }
/// How many choices are to reread in view.
pub fn count(items: &[Rec]) -> usize { items.iter().map(|r| of(r).len()).sum() }
/// What an empty list says.
pub const NONE: &str = "No choice to reread.";
/// The choices of a task, each in a line of words.
pub fn words(r: &Obj) -> Vec<String> { of(r).into_iter().map(|c| crate::shown::words::clean(&line(c))).collect() }
/// Each choice in the lines it takes under its task's row, while the filter shows.
pub fn under(s: &State, r: &Obj, width: usize) -> Vec<Vec<Inked>> {
    if !on(s) { return vec![]; }
    let lead = 4.min(width.saturating_sub(1));
    words(r).into_iter().map(|w| Inked::of(w, Ink::Soft).wrap(width.saturating_sub(lead).max(1)).into_iter().map(|l| Inked::spaces(lead).add(l)).collect()).collect()
}
