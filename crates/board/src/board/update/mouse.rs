//! The mouse wheel and the click: the wheel scrolls the chat's message under the pointer and the whole-task page, and
//! moves between tasks over the list; a click on a row selects it, a click on the selected task opens it, a click on a
//! heading's caret folds or unfolds it, a click on the filter row shows that filter, a click on a button under the text
//! box presses its key. While the box holds words, who they are for is locked: the wheel then moves the view of the
//! list (as it does under To reread, whose choices are longer than a row) and never the selection, and a click selects nothing and presses nothing.
use super::Effect;
use crate::board::{keys::{press_of, Press, K}, view::key_hits::{Action, Hit}};
use crate::board::state::{Mode, State};
use crate::json::Js;
use crate::shown::ink::Ink;

/// What a click says while the box holds words.
pub const TYPED: &str = "Send or put away what you typed first: a click does not change who gets it.";
/// Lines of text one step of the wheel scrolls.
const WHEEL: i64 = 2;
fn locked(s: &State) -> bool { s.mode == Mode::New && !s.value().trim().is_empty() }
pub fn wheel(s: &mut State, y: usize, by: i64, _fx: &mut Vec<Effect>) {
    if s.leaving || s.setup.is_some() || s.ask.is_some() || !s.paste_text.is_empty() { return; }
    let d = if by < 0 { -1 } else { 1 };
    if let Some((from, to)) = s.chat_rows { if y >= from && y < to { super::chat::scroll(s, by * WHEEL); return; } }
    if s.menu.is_some() { let n = super::menu::items(s).len(); return super::menu::step(s, d, n); }
    if s.full || s.auto_open { return super::actions::scroll_panel(s, by * WHEEL); }
    if locked(s) || super::reread::on(s) { s.top_free = true; s.top = (s.top as i64 + d * WHEEL).max(0) as usize; return; }
    s.stick.clear();
    super::list::step(s, d);
    super::list::sync_reply(s);
}
/// The task under the pointer in the drawn frame, if the list is taking clicks.
pub fn task_at(s: &State, x: usize, y: usize) -> Option<&str> {
    let id = row_at(s, x, y)?;
    s.rows.iter().any(|r| matches!(r, crate::board::state::Row::Rec(r) if r.s("id") == id)).then_some(id)
}
fn row_at(s: &State, x: usize, y: usize) -> Option<&str> {
    let (top, wide) = s.list_at?;
    if x >= wide { return None; }
    s.list_ids.get(y.checked_sub(top)?).map(String::as_str).filter(|id| !id.is_empty())
}
fn key_at(s: &State, x: usize, y: usize) -> Option<Hit> {
    s.key_hits.iter().find(|h| h.row == y && (h.from..h.to).contains(&x)).copied()
}
fn button_at(s: &State, x: usize, y: usize) -> Option<K> {
    s.bar_hits.iter().find(|h| h.0 == y && (h.1..h.2).contains(&x)).map(|h| h.3)
}
/// Clickable controls handle each click themselves, even when tapped in quick succession.
pub fn control_at(s: &State, x: usize, y: usize) -> bool {
    key_at(s, x, y).is_some() || button_at(s, x, y).is_some()
}
pub fn open_selected(s: &mut State, id: &str, _fx: &mut Vec<Effect>) {
    if s.full || s.sel != id || !super::buttons::live(s) { return; }
    if s.current().is_some() { super::actions::open_panel(s); }
}
/// Select a task, or open the one already selected. A heading's caret folds it.
pub fn click(s: &mut State, x: usize, y: usize, fx: &mut Vec<Effect>) {
    if s.leaving || s.setup.is_some() || !s.paste_text.is_empty() { return; }
    if let Some(hit) = key_at(s, x, y) {
        let menu_body = s.menu.is_some() && Some(y) != s.key_hint_row;
        let scrolls_detail = s.full && s.menu.is_none() && Some(y) == s.key_hint_row
            && matches!(hit.action, Action::Key(K::Up | K::Down));
        // Scrolling keeps the hint in place. A second click may arrive before the next draw.
        if !scrolls_detail {
            s.key_hits.clear();
            s.bar_hits.clear();
        }
        match hit.action {
            Action::Needs(button) if s.menu.is_none() && s.ask.is_none() => super::needs::press(s, button, fx),
            Action::Menu(index) if menu_body => super::menu::click(s, index, fx),
            Action::Key(key) => {
                if menu_body && !matches!(key, K::Back | K::Menu) { s.menu = None; }
                if let Some(press) = press_of(key) { super::keys::handle(s, &press, fx); }
            }
            Action::Skills if menu_body => {
                s.menu = None;
                super::keys::handle(s, &Press::char('/'), fx);
            }
            _ => {}
        }
        return;
    }
    if s.ask.is_some() || s.menu.is_some() || s.auto_open { return; }
    // A click on a button of the text box's bottom edge presses its key (update/buttons.rs).
    if let Some(k) = button_at(s, x, y) { return super::buttons::click(s, k, fx); }
    if s.full { return; }
    let Some((top, _)) = s.list_at else { return };
    // A click on the filter row shows that filter (view/shows_row.rs).
    if let Some(n) = s.show_hits.iter().find(|h| h.0 == y && x >= h.1 && x < h.2).map(|h| h.3) {
        if locked(s) { return s.flash(TYPED, Ink::Muted); }
        if n == crate::board::view::shows_row::MACHINE { return super::remotes::next_scope(s, fx); }
        return super::shows::set(s, n, fx);
    }
    let Some(id) = row_at(s, x, y).map(str::to_owned) else { return };
    if locked(s) { if id != s.sel { s.flash(TYPED, Ink::Muted); } return; }
    if id == s.sel && s.current().is_some() { return open_selected(s, &id, fx); }
    s.stick.clear();
    // A click on a heading's caret folds it or unfolds it; on the rest of a machine's or a project's row (or All
    // machines', or an archived project's) it selects the row, as on a task's: its keys are then a button away. A
    // status group's heading has nothing to select for: a click anywhere on it folds it.
    if super::heads::is_head(&id) {
        let caret = s.list_carets.get(y - top).copied().flatten().is_some_and(|c| x == c || x == c + 1);
        let row = ["machine\t", "repo\t", "all"].iter().any(|k| id.strip_prefix(super::heads::HEAD).is_some_and(|r| r.starts_with(k)));
        if caret || !row { super::heads::toggle(s, &id, fx); return super::list::sync_reply(s); }
    }
    s.sel = id.clone();
    super::list::relist(s);
    // A machine's or a project's row: the chat points at its coordinator, as space does (the top row's is the one it
    // talks to already).
    if super::coords::of_head(s, &id).is_some() && id != super::top::top_id(s) && !(s.reply && s.reply_id == id) { super::coords::flip(s); }
    super::list::sync_reply(s);
    if s.current().is_some_and(|r| crate::board::view::panel::needs::list_question(s, r).is_some()) { open_selected(s, &id, fx); }
}
