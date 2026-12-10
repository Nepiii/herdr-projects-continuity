//! What the board was like when it last closed: selection, filter (and the filter row's), grouping, draft, side panel,
//! chat, whose board, the words put
//! away, the folded headings, whose herdr sidebar it lists the machines in the order of. The popup has a file of its
//! own: a board may run in a tab at the same time, and each keeps its own. The first popup starts from the tab's view,
//! without its draft.
use crate::board::state::{Away, Mode, State};
use crate::json::*;
use crate::store::files::{data_dir, read_obj, write_json};
use std::path::PathBuf;

pub fn file(popup: bool) -> PathBuf { data_dir().join(if popup { "view-popup.json" } else { "view.json" }) }
pub fn read(popup: bool) -> Obj {
    if !popup { return read_obj(&file(false)).unwrap_or_default(); }
    if let Some(own) = read_obj(&file(true)) { return own; }
    let mut tab = read_obj(&file(false)).unwrap_or_default();
    tab.del("draft"); tab.del("away"); tab.del("legacyAway");
    tab
}
pub fn apply(s: &mut State, p: &Obj) {
    s.by_repo = p.b("byRepo"); s.side = p.b("side"); s.scope = p.t("scope"); s.told = p.i("told");
    s.sel = p.t("sel"); s.filter = p.t("filter");
    s.folded = p.arr("folded").iter().filter_map(|x| x.as_str()).map(String::from).collect();
    if p.b("draft") { s.input.set_text(p.s("draft")); }
    // So do words that were put away: ctrl+z still brings them back after the board closed or reloaded itself.
    s.draft_away = read_away(p, "away");
    s.legacy_away = read_away(p, "legacyAway");
    s.chat_open = p.s("chat") != "closed";
    s.sidebar_from = p.at("sidebarFrom").as_str().map(String::from);
    // The filter shown and the third grouping (update/shows.rs, update/keys.rs).
    s.show = (p.i("show").max(0) as usize).min(crate::board::update::shows::SHOWS.len() - 1);
    s.by_machine = p.b("byMachine") && !s.by_repo;
}
fn read_away(p: &Obj, key: &str) -> Option<Away> {
    let a = p.at(key);
    a.b("text").then(|| Away { text: a.t("text"), to: a.t("to"), cwd: if a.b("cwd") { a.t("cwd") } else { p.t("cwd") }, warned: false, unaddressed: !a.b("to") && !a.b("recipientKnown") })
}
fn saved_away(s: &State, d: &Away) -> Value {
    json!({ "text": d.text, "to": d.to, "recipientKnown": !d.unaddressed, "cwd": if d.cwd.is_empty() { &s.ctx.cwd } else { &d.cwd } })
}
/// An active draft could not change scope while it held text. A parked draft could,
/// so its destination comes only from its own record.
pub fn terminal_scope(s: &mut State) {
    s.fixed_scope = true;
    if !s.scope.is_empty() && s.scope != "*" {
        let to = crate::board::update::heads::machine_id(&s.scope);
        if !s.value().trim().is_empty() {
            s.legacy_away = s.draft_away.take();
            s.draft_away = Some(Away { text: s.value(), to, cwd: s.ctx.cwd.clone(), warned: false, unaddressed: false });
            s.input.set_text("");
        }
    }
    s.scope.clear(); // before discovery, only this machine is known
}
pub fn save(s: &State) {
    let draft = if s.mode == Mode::New && !s.reply { s.value() } else { String::new() };
    let away = if s.mode == Mode::New && s.reply && !s.value().trim().is_empty() { json!({ "text": s.value(), "to": s.reply_id, "recipientKnown": true }) }
        else { s.draft_away.as_ref().map(|d| saved_away(s, d)).unwrap_or(Value::Null) };
    let saved_cwd = if draft.is_empty() { s.ctx.cwd.clone() } else { crate::board::update::setup::draft_home(s) };
    let _ = write_json(&file(s.ctx.popup), &json!({ "byRepo": s.by_repo, "byMachine": s.by_machine, "show": s.show, "side": s.side, "scope": s.scope, "sel": s.sel, "filter": s.filter, "told": s.told, "draft": draft, "chat": if s.chat_open { "open" } else { "closed" }, "cwd": saved_cwd, "away": away, "legacyAway": s.legacy_away.as_ref().map(|d| saved_away(s, d)), "folded": s.folded, "sidebarFrom": s.sidebar_from }));
}
