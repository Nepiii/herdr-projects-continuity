//! The request to approve left for a board by the herdr action that has no screen to ask on.
use crate::clock::now;
use crate::err::Res;
use crate::json::*;
use crate::store::files::{data_dir, read_obj, write_json};

/// The herdr action "approve the task in the focused pane" has no screen to ask on: it leaves the request here and
/// opens the board, which asks "Merge?" before anything is merged. `to`: the pane of the board that was shown for it.
fn approve_file() -> std::path::PathBuf { data_dir().join("approve-request.json") }
pub fn ask_approve(id: &str, socket: &str, to: &str) -> Res<()> {
    let mut q = obj(json!({ "id": id, "socket": socket, "at": now() }));
    if !to.is_empty() { q.put("to", to); }
    write_json(&approve_file(), &Value::Object(q))
}
pub fn take_approve(socket: &str, me: &str) -> String {
    let Some(q) = read_obj(&approve_file()) else { return String::new() };
    if !crate::herdr::cli::same_socket(q.s("socket"), socket) { return String::new(); }
    let fresh = now() - q.i("at") < 15000;
    if fresh && q.b("to") && !me.is_empty() && q.s("to") != me { return String::new(); } // the other board's
    let _ = std::fs::remove_file(approve_file());
    if fresh { q.t("id") } else { String::new() }
}
