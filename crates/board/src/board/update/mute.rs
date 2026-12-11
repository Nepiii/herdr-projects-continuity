//! A machine that answered, then stopped: its tasks stay where they were, each row marked `seenAt` (when its machine
//! last sent it), so a task that waits for you is not lost while its machine is silent. The row says `last seen 14:32`
//! (shown/row_says.rs), and the line above the list says since when the machine does not answer.
use crate::board::data::Remote;
use crate::json::*;
use crate::remote::outages::when;

/// Every row of the machine marked with when it was last read.
pub fn stamp(m: &mut Remote) {
    let at = m.seen_at;
    for r in m.items.iter_mut() {
        if r.i("seenAt") == at { continue; }
        let mut o = (**r).clone();
        o.put("seenAt", at);
        *r = std::sync::Arc::new(o);
    }
}
/// Does it show tasks it last sent, though it does not answer now?
pub fn kept(m: &Remote) -> bool { !m.ok && m.seen_at > 0 && m.why.is_some() }
/// The line above the list for such a machine: `vm-a does not answer since 14:35 (cannot connect …): its tasks as last
/// seen at 14:32.`
pub fn line(m: &Remote, now: i64) -> String {
    let why = m.why.as_ref().map(|w| w.t("line")).filter(|w| !w.is_empty()).unwrap_or_else(|| "it did not answer".into());
    let since = if m.down_at > 0 { format!(" since {}", when(m.down_at, now)) } else { String::new() };
    format!("{} does not answer{since} ({why}): its tasks as last seen at {}.", m.machine.label, when(m.seen_at, now))
}
