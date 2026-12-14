//! A task's activity token and the individual checks and changed files on its GitHub pull request.
use super::kit::Kit;
use crate::board::{state::State, theme::Theme};
use crate::json::*;
use crate::shown::{ink::{Ink, Inked}, words::age};

pub fn running(k: &mut Kit, t: &Theme, r: &Obj, now: i64) {
    use crate::flow::sidebar_stage::{activity::*, stage_of};
    let running = stage_of(r, now);
    let (name, mark, ink) = match running.activity {
        CHECK => ("Local check", "⊡", Ink::RadarCheck),
        TESTS => ("Local tests", "⊞", Ink::RadarTests),
        REVIEW => ("Review", "◉", Ink::RadarReview),
        QA => ("QA", "⍟", Ink::RadarQa),
        CI => ("GitHub CI", "⊛", Ink::RadarCi),
        MERGE => ("Merge", "⌥", Ink::RadarMerge),
        SETUP => ("Setup", "⌂", Ink::RadarSetup),
        _ => return,
    };
    let mut lines = vec![k.head("Activity", None)];
    let tint = if t.web { Ink::Accent } else { ink };
    lines.extend(k.fact("Running", k.flow(vec![
        Inked::of(format!("{mark} {name}"), tint),
        if running.since > 0 { Kit::dim(format!("for {}", age(now.saturating_sub(running.since)))) } else { Inked::new() },
    ], None, " · ")));
    if !running.detail.is_empty() { lines.extend(k.fact_text("Now", &running.detail)); }
    k.part(lines);
}

pub fn github(k: &mut Kit, s: &State, r: &Obj) {
    if s.ctx.web || !r.b("pr") { return; }
    let mut lines = vec![k.head("GitHub CI", None)];
    let result = s.ci.result.as_ref().filter(|_| s.ci.id == r.s("id") && s.ci.pr == r.s("pr"));
    if let Some(result) = result {
        let url = r.s("pr");
        let label = |text: &str, ink: Ink, link: &str| {
            let line = Inked::of(text, ink);
            if crate::re!(r"^https://\S+$").is_match(link) { line.link(link) } else { line }
        };
        if result.b("state") { lines.extend(k.fact("PR", vec![label(result.s("state"), Ink::Soft, url)])); }
        if result.b("head") { lines.extend(k.fact_text("Commit", result.s("head"))); }
        for job in result.arr("jobs") {
            let state = job.s("state");
            // One `merge.ignoreChecks` names: shown, greyed, and said to count for nothing.
            let (icon, ink) = if job.b("ignored") { ("-", Ink::Muted) } else if crate::flow::git::CHECK_GOOD.contains(&state) { ("✓", Ink::RadarDone) }
                else if crate::flow::git::CHECK_BAD.contains(&state) { ("!", Ink::RadarBlocked) } else { ("⊛", Ink::RadarCi) };
            let name = if job.b("name") { job.s("name") } else { "(unnamed check)" };
            let ignored = if job.b("ignored") { " · ignored" } else { "" };
            lines.extend(k.wrap(&format!("{icon} {name} · {state}{ignored}")).into_iter().map(|l| label(&l.text(), ink, job.s("link"))));
        }
        if result.b("error") { lines.extend(k.wrap(result.s("error")).into_iter().map(|l| l.recolor(Ink::Red))); }
        else if result.arr("jobs").is_empty() { lines.extend(k.wrap("GitHub lists no jobs for this pull request.")); }
        for unread in strings(result.at("unread")) { lines.extend(k.wrap(&unread).into_iter().map(|l| l.recolor(Ink::Muted))); }
    } else { lines.extend(k.wrap("Reading the pull request and its jobs.")); }
    k.part(lines);
    if let Some(result) = result.filter(|j| !j.arr("files").is_empty()) {
        let mut files = vec![k.head("Files in the pull request", None)];
        files.extend(result.arr("files").iter().flat_map(|f| k.wrap(f.s("path"))));
        k.part(files);
    }
}
