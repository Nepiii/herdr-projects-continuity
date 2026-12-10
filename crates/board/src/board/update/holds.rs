//! What each task holds up, put on its row as `holdsUp`: the names of the queued tasks, of this machine and of every
//! other machine the board heard from, that still wait for it (after/holds.rs). Made from every task read, never
//! from the list in view, so a waiting task a filter hides still counts. Its row's line and its panel say it.
use crate::board::state::{Rec, State};
use crate::board::tags::number_tag;
use crate::json::*;

/// Every row of this machine and of the others, `holdsUp` brought up to date: set where it holds one up, gone where not.
pub fn mark(s: &mut State) {
    let here = crate::remote::sidebar::Here { names: crate::remote::own_names::own_names(), session: s.data.session.clone() };
    let machines: Vec<crate::remote::Machine> = s.remotes.values().map(|m| m.machine.clone()).collect();
    let far: crate::after::holds::Far = s.remotes.iter().map(|(l, m)| (l.to_lowercase(), m.sidebar.as_deref().map(|list| crate::remote::sidebar::far_labels(list, &machines, &here)).unwrap_or_default())).collect();
    let all: Vec<Rec> = s.data.items.iter().cloned().chain(s.remotes.values().flat_map(|m| m.items.iter().cloned())).collect();
    let waiting: Vec<&Obj> = all.iter().map(|r| &**r).filter(|w| w.s("stage") == crate::after::STAGE).collect();
    let keys = s.data.keys.clone();
    let name = |w: &Obj| { let tag = if w.b("host") { number_tag(w, &keys, "*", true) } else { number_tag(w, &keys, "", false) }; if tag.is_empty() { w.t("id") } else { tag } };
    let names_of = |r: &Obj| -> Vec<String> { crate::after::holds::held(r, &waiting, &far).into_iter().map(name).collect() };
    let fix = |r: &mut Rec| {
        let n = names_of(r);
        let had = strings(r.at("holdsUp"));
        if n == had { return; }
        let o = std::sync::Arc::make_mut(r);
        if n.is_empty() { o.del("holdsUp"); } else { o.put("holdsUp", n); }
    };
    let mut mine = std::mem::take(&mut s.data.items);
    mine.iter_mut().for_each(&fix);
    let mut far: Vec<(String, Vec<Rec>)> = s.remotes.iter_mut().map(|(l, m)| (l.clone(), std::mem::take(&mut m.items))).collect();
    for (_, items) in far.iter_mut() { items.iter_mut().for_each(&fix); }
    s.data.items = mine;
    for (l, items) in far { if let Some(m) = s.remotes.get_mut(&l) { m.items = items; } }
}
