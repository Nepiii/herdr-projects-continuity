//! The motif required on every blocked report, its displayed kind, and the route for waiting for a result.
use super::filing::Report;
use crate::err::Res;
use crate::finish::review_limit::MOTIF as LIMIT;
use crate::json::*;
use crate::limits::budget::MOTIF as BUDGET;
use crate::store::motifs::{family, ALIASES, FAMILIES, REVERSIBLE};
use crate::store::tasks::Task;

const RESULT: &str = "attente-resultat";
const WAIT_FOR_RESULT: &str = "attends toi-même ; report --state working --eta <minutes> ; le board te réveille à cette heure";

/// Keep the old motifs' marks. A third-party wait can still be filed as waiting on others.
pub fn kind_of(r: &Report) -> &str {
    match r.motif.as_deref() {
        Some("acces") => "auth",
        Some("irreversible" | "meta-analyse") => "permission",
        Some("message-tiers") if r.kind == "other" => "other",
        _ => "question",
    }
}

pub fn flag() -> String {
    let usable = FAMILIES.into_iter().filter(|name| *name != RESULT).chain(REVERSIBLE).collect::<Vec<_>>();
    format!("--motif <{}>", usable.join("|"))
}

pub fn refuse(t: Option<&Task>, state: &str, motif: Option<&str>) -> Res<()> {
    if state != "blocked" { return Ok(()); }
    let why = match motif {
        Some(RESULT) => crate::fail!("{WAIT_FOR_RESULT}"),
        Some(BUDGET) => format!("only the board sets {BUDGET}, when a task reached its tokens"),
        Some(LIMIT) => format!("only the board sets {LIMIT}, when a task's automatic rounds are used up"),
        Some(m) if family(m).is_some() => return Ok(()),
        Some(m) => format!("\"{m}\" is no motif"),
        None => "a blocked report needs a motif".into(),
    };
    let aliases = ALIASES.into_iter().map(|(name, _)| name).filter(|name| ![LIMIT, BUDGET].contains(name)).chain(REVERSIBLE).collect::<Vec<_>>().join(", ");
    let (subject, next) = t.map_or_else(
        || (String::new(), " Specify a task id to report that it is blocked.".to_string()),
        |task| (format!("{}: ", task.s("id")), format!(" For any other question, take the option you recommend and carry on, noting it as a choice: {}", super::choices::form(task))),
    );
    crate::fail!("{subject}{why}. Choices: {} (also accepted: {aliases}; only the board sets {LIMIT} and {BUDGET}). For {RESULT}: {WAIT_FOR_RESULT}.{next}", FAMILIES.join(", "))
}
