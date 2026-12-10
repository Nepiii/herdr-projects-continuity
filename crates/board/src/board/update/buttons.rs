//! The buttons on the text box's bottom edge: for the selected row, the keys that act on it (a task's, a machine's or
//! a project's coordinator's, an automation's), each a click away. A click runs the key's action directly so it
//! works even with no shortcut assigned. With words in the box there are no buttons.
use super::Effect;
use crate::board::keys::{entry, K};
use crate::board::state::{Mode, State};
use crate::json::*;
use crate::shown::ink::Ink;

/// The keys that may have a button, in the order they stand.
pub const BAR: [K; 8] = [K::Talk, K::Panel, K::Open, K::Yes, K::Delegate, K::Stop, K::Archive, K::Settings];
/// Whether the buttons act now: the list is on show with nothing typed and nothing over it (a question, the menu, the
/// settings page, find, the skill list, the whole task).
pub fn live(s: &State) -> bool {
    !s.leaving && s.mode == Mode::New && s.value().is_empty() && s.ask.is_none() && s.menu.is_none() && s.setup.is_none() && s.paste_text.is_empty()
        && s.editing.is_none() && !s.auto_open && s.job().is_none() && super::skills::shown(s).is_empty()
}
/// The buttons for the selected row right now, each a key and its words on the web board.
pub fn of(s: &State) -> Vec<(K, &'static str)> {
    if !live(s) { return vec![]; }
    let r = s.current().cloned();
    if s.full {
        return r.as_ref().filter(|r| !s.ctx.web && super::open_task::can_open_agent(s, r))
            .map(|_| vec![(K::Open, "Open conversation in Herdr")]).unwrap_or_default();
    }
    // Approve and put an agent on it only where the hint line offers them: the ? menu names them on every task.
    let offered: Vec<K> = crate::board::view::hints::hints(s, r.as_ref(), None).0.into_iter().filter_map(|h| h.action).collect();
    let mut buttons: Vec<_> = BAR.iter().copied().filter(|k| applies(s, *k, r.as_ref(), &offered)).filter_map(|k| {
        let word = match k {
            K::Panel => "Full task",
            K::Delegate => "Start agent",
            K::Yes if r.as_ref().is_some_and(|r| ["approval", "plan"].contains(&r.s("stage")) && r.s("state") == "blocked" && !r.b("syncBlocked")) => "Approve",
            _ => entry(k).web?,
        };
        Some((k, word))
    }).collect();
    if let Some(at) = buttons.iter().position(|button| *button == (K::Yes, "Approve")) {
        let approve = buttons.remove(at);
        buttons.insert(0, approve);
        if let Some(at) = buttons.iter().position(|(k, _)| *k == K::Panel) {
            let detail = buttons.remove(at);
            buttons.insert(1, detail);
        }
    }
    buttons
}
fn applies(s: &State, k: K, r: Option<&Obj>, offered: &[K]) -> bool {
    // An automation's row: its keys do the automation's own things (on and off, fire, remove), which the words of these
    // buttons do not say; only its settings are a button.
    if let Some(a) = s.auto() { return k == K::Settings && super::autos::can_set(a); }
    if let Some(r) = r {
        let kept = !r.b("archivedAt");
        return match k {
            K::Talk => kept,
            // Only where there is an agent to go into, as on the web board.
            K::Open => super::open_task::can_open_agent(s, r),
            K::Yes | K::Delegate => kept && offered.contains(&k),
            // On an archived task its stop key removes it for good, which a button called Stop does not say.
            K::Stop => kept,
            _ => true,
        };
    }
    // A project's row in the archive has no coordinator, but its archive key restores it.
    if k == K::Archive && super::heads::selected(s).is_some() { return !super::archive_project::says(s).is_empty(); }
    // A machine's or a project's row (All machines' too): its coordinator's. A status group's heading has none. The top
    // row's is the one the chat talks to already: Talk would change nothing there.
    if super::pilot::selected(s).is_none() { return false; }
    match k {
        K::Talk => s.sel != super::top::top_id(s),
        K::Open | K::Stop => true,
        K::Settings => super::edit::whose_here(s).is_ok(),
        _ => false,
    }
}
/// Run the clicked button's action while the list can accept it.
pub fn click(s: &mut State, k: K, fx: &mut Vec<Effect>) {
    if !live(s) { if !s.value().trim().is_empty() { s.flash(super::mouse::TYPED, Ink::Muted); } return; }
    if k == K::Menu {
        if let Some(press) = crate::board::keys::press_of(k) { super::keys::handle(s, &press, fx); }
        return;
    }
    if !of(s).iter().any(|(key, _)| *key == k) { return; }
    let r = s.current().cloned();
    s.stick.clear();
    s.top_free = false;
    s.closing = None;
    if s.msg_kind != Ink::Red { s.msg.clear(); }
    super::keys::run(s, k, r.as_ref(), fx);
    super::list::sync_reply(s);
    s.lone_at = 0; // a click is no input line: no enter of its own follows it
}
