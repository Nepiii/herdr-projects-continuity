//! A working agent's reported ETA is a one-shot reminder, delivered by its machine's keeper.
use crate::actions::filing::Report;
use crate::clock::now;
use crate::err::Res;
use crate::flow::{live, ready, send, task::h};
use crate::herdr::cli::same_socket;
use crate::json::*;
use crate::runner::{runner_alive, spawn_runner};
use crate::store::inbox::queue_text;
use crate::store::measures::requests::{self, By};
use crate::store::tasks::{assert_unarchived, change_with, minutes, one_line, update, Change, Task};

const MESSAGE: &str = "l'heure prévue est passée, relève ton résultat";

pub fn report(cur: &Task, r: &Report) -> Res<Task> {
    let id = cur.s("id");
    let Some(mins) = r.eta.as_ref().and_then(minutes) else { crate::fail!("{id}: --eta needs a number of minutes."); };
    let _actor = requests::by(By::Agent);
    update(id, |t| {
        assert_unarchived(t)?;
        crate::limits::budget::held(t)?;
        if !["working", "asks"].contains(&t.s("stage")) || t.b("dropped") || runner_alive(t) {
            crate::fail!("{id}: only its working agent can schedule an ETA wake.");
        }
        let n = ready::next_report(t);
        let at = now();
        t.put("etaWake", json!({ "at": at + mins * 60_000, "report": n }));
        t.put("stage", "working");
        t.put("msg", one_line(&r.msg, 2048));
        for key in ["blocked", "selfBlocked", "kind", "question", "suggest"] { t.del(key); }
        ready::cancel(t);
        Ok(Change::Write)
    })
}

pub fn pass(socket: &str, tasks: &[Task], now: i64) {
    for seen in tasks.iter().filter(|t| due(t, socket, now)) {
        let id = seen.s("id");
        let take = |t: &Task| t.at("etaWake") == seen.at("etaWake") && t.at("link") == seen.at("link") && due(t, socket, now);
        let keep = seen.b("mergeIntent");
        if !seen.b("asleep") {
            let reading = seen.at("live");
            if reading.b("down") || reading.b("away") || reading.is_null() { continue; }
            let pane = seen.at("link").s("pane");
            if reading.b("gone") {
                restart(seen, take, true);
                continue;
            }
            let Ok(agent) = h(seen).agent_get(pane) else { continue };
            let Some(agent) = agent else { restart(seen, take, false); continue };
            let cwd = crate::store::repos::cwd_of(seen);
            if !live::owns_pane(seen, &agent) || crate::flow::pane_owner::coordinators_pane(socket, pane, agent.s("terminal_id"))
                || ![agent.s("cwd"), agent.s("foreground_cwd")].into_iter().any(|dir| crate::hook::same_dir(dir, &cwd)) { continue; }
        }
        let _ = send::send_own_if(id, MESSAGE, "eta", keep, obj(json!({ "etaWake": null })), 0, take);
    }
}

fn restart(seen: &Task, take: impl Fn(&Task) -> bool, gone: bool) {
    let id = seen.s("id");
    let mut taken = false;
    let prompt = send::with_tail(seen, MESSAGE);
    let queued = change_with(id, 300, false, |t| {
        if !take(t) { return Ok(Change::Keep); }
        taken = true;
        t.del("etaWake");
        if gone { // Its old pane id might now belong to another task.
            let link = t.obj_mut("link");
            for key in ["pane", "terminal", "tab", "workspace"] { link.del(key); }
        }
        Ok(Change::Write)
    }, || queue_text(id, &prompt, Obj::new()));
    if queued.is_ok() && taken { spawn_runner("restart", id, &[]); }
}

fn due(t: &Task, socket: &str, now: i64) -> bool {
    t.s("stage") == "working" && !t.b("archivedAt") && t.at("etaWake").at("at").is_number()
        && t.at("etaWake").i("at") <= now && same_socket(t.at("link").s("socket"), socket) && !runner_alive(t)
}
