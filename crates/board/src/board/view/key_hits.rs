//! Click targets measured in terminal cells for the shortcuts drawn by the hints and the menu.
use crate::board::keys::{name, K, KEYS};
use crate::text::width;

#[derive(Clone, Copy, Debug)]
pub enum Action { Key(K), Menu(usize), Skills, Needs(crate::board::update::needs::Button) }

#[derive(Clone, Copy, Debug)]
pub struct Hit { pub row: usize, pub from: usize, pub to: usize, pub action: Action }

/// A group can show several keys (like the two arrows) without a space between their labels.
pub fn labels(label: &str, keys: impl IntoIterator<Item = K>, row: usize, mut from: usize) -> Vec<Hit> {
    let mut keys: Vec<_> = keys.into_iter().map(|k| (name(k), k)).filter(|(name, _)| !name.is_empty()).collect();
    keys.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    let mut remaining = label;
    let mut hits = Vec::new();
    while !remaining.is_empty() {
        let trimmed = remaining.trim_start();
        from += width(&remaining[..remaining.len() - trimmed.len()]);
        remaining = trimmed;
        let Some((name, key)) = keys.iter().find(|(name, _)| remaining.starts_with(name)) else { break };
        let to = from + width(name);
        hits.push(Hit { row, from, to, action: Action::Key(*key) });
        from = to;
        remaining = &remaining[name.len()..];
    }
    hits
}

pub fn hint(label: &str, key: Option<K>, from: usize) -> Vec<Hit> {
    labels(label, KEYS.iter().map(|k| k.id).filter(|k| key.is_none_or(|id| id == *k)), 0, from)
}
