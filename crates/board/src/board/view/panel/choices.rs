//! The choices the task's agent took by itself (`report --choix`), in the task panel: beside the list each one's question
//! and the option taken, full screen also why, the proof, its commit, whether it is to be confirmed, and your answer.
use super::kit::{Kit, Part};
use super::Ctx;
use crate::actions::reread;
use crate::json::*;
use crate::shown::words::brief;

/// Returns whether something is shorter here than on the full screen.
pub fn choices(k: &mut Kit, c: &Ctx, r: &Obj) -> bool {
    let all = r.arr("choix");
    if all.is_empty() { return false; }
    let mut lines = vec![k.head(&format!("Choices · {}", all.len()), None)];
    for x in all {
        let name = format!("Choice {}", x.t("n"));
        if !c.full { lines.extend(k.fact_text(&name, &brief(&format!("{} → {}", x.s("question"), x.s("option")), 200, " …"))); continue; }
        lines.extend(k.fact_text(&name, x.s("question")));
        for (label, v) in [("Option", x.t("option")), ("Why", x.t("pourquoi")), ("Proof", x.t("preuve"))] { lines.extend(k.fact_text(label, &v)); }
        lines.extend(k.fact_text("Commit", &reread::commit_words(x)));
        lines.extend(k.fact_text("To confirm", match x.at("aConfirmer") { Value::Null => "not set", v if truthy(v) => "yes", _ => "no" }));
        if !truthy(x.at("aConfirmer")) { lines.extend(k.fact_text("Reread", &reread::answer_words(x))); }
    }
    // Short of room the choices go, the last first; the headline with their number stays longest.
    let (w, whole) = (k.w, lines.clone());
    let mut p = Part::of(lines);
    p.pri = 2; p.min = 2; p.last = Some(1);
    p.at = Some(Box::new(move |n| if n < 1 { vec![] } else { Kit::first(&whole[1..], n - 1, w).into_iter().fold(vec![whole[0].clone()], |mut v, l| { v.push(l); v }) }));
    p.name = "choices";
    k.parts.push(p);
    !c.full
}
