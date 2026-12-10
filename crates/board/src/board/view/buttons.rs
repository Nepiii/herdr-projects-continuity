//! The buttons drawn into the text box's bottom edge (update/buttons.rs): `╰─ Talk space ─ Open agent alt+o ─ Stop
//! ctrl+x ─╯`, with the assigned shortcut beside each action. As many as fit, from the first, then how many are
//! left out. Where each stands is kept for a click.
use crate::board::keys::{name, K};
use crate::board::state::State;
use crate::shown::ink::{Ink, Inked};

/// The bottom edge `rule`, `width` cells, with the buttons in it, and where each stands: first and past-last cell, key.
/// An edge that says something of its own (more of a draft below) is left as it is.
pub fn edge(s: &State, rule: &Inked, width: usize) -> (Inked, Vec<(usize, usize, K)>) {
    let plain = rule.text().chars().all(|c| "─╰╯".contains(c));
    let list = if plain && rule.width() == width { crate::board::update::buttons::of(s) } else { vec![] };
    if list.is_empty() { return (rule.clone(), vec![]); }
    // Two cells of the edge before the first, one after each, and at least one more at the end; where not all fit, as
    // many as do and, dimmed, how many are left out (`+2`): the ? menu has them all.
    let pieces: Vec<Inked> = list.iter().map(|(k, word)| {
        let key = if *k == K::Panel && !name(*k).is_empty() { name(K::Enter) } else { name(*k) };
        let label = Inked::plain(format!(" {word} "));
        if key.is_empty() { label } else { label.add(Inked::of(format!("{key} "), Ink::Muted)) }
    }).collect();
    let more = |n: usize| if n < pieces.len() { format!(" +{} ", pieces.len() - n).len() + 1 } else { 0 };
    let fits = |n: usize| 2 + pieces[..n].iter().map(|p| p.width() + 1).sum::<usize>() + more(n) < width;
    let Some(n) = (0..=pieces.len()).rev().find(|n| fits(*n)) else { return (rule.clone(), vec![]) };
    let (mut out, mut x, mut hits) = (cells(rule, 0, 2), 2, vec![]);
    for (b, (k, _)) in pieces.into_iter().zip(&list).take(n) {
        let w = b.width();
        hits.push((x, x + w, *k));
        out = out.add(b).add(cells(rule, x + w, 1));
        x += w + 1;
    }
    if n < list.len() { let m = Inked::of(format!(" +{} ", list.len() - n), Ink::Muted); let w = m.width(); hits.push((x, x + w, K::Menu)); out = out.add(m).add(cells(rule, x + w, 1)); x += w + 1; }
    (out.add(rule.skip(x)), hits)
}
/// `n` cells of the edge from cell `from`, in its ink.
fn cells(rule: &Inked, from: usize, n: usize) -> Inked {
    let mut out = Inked::new();
    let mut room = n;
    for mut p in rule.skip(from).0 {
        if room == 0 { break; }
        if crate::text::width(&p.t) > room { p.t = crate::text::head(&p.t, room).to_string(); }
        room -= crate::text::width(&p.t).min(room);
        out.0.push(p);
    }
    out
}
