//! `herdr-projects choix`: the choices to reread on this machine, and your answer to one: `choix ok <id> <n>`, or
//! `choix corriger <id> <n> <text>`.
use crate::actions::{correct, reread};
use crate::err::Res;
use crate::json::*;

fn json_of(t: &Obj, c: &Value) -> Value { json!({ "id": t.s("id"), "title": t.s("title"), "n": c.i("n"), "question": c.s("question"), "option": c.s("option"), "pourquoi": c.s("pourquoi"), "commit": c.at("commit"), "at": c.at("at") }) }
fn words(t: &Obj, c: &Value) -> String { format!("{} {}  {}\n  {}\n  → {}\n  why: {}\n  commit: {}", t.s("id"), c.t("n"), t.s("title"), c.s("question"), c.s("option"), c.s("pourquoi"), reread::commit_words(c)) }
/// Who answers: "coordinator" when one passes your answer on, "" for you. Never an agent, nor a turn one started.
fn who(agent: bool) -> Res<&'static str> {
    let co = crate::autopilot::turn::caller();
    if agent || co.as_ref().is_some_and(|c| crate::autopilot::turn::agents_turn(c).is_some()) { crate::fail!("A choice is reread by the human, never by a task's agent or reviewer."); }
    Ok(if co.is_some() { "coordinator" } else { "" })
}
/// `agent`: run by a task's agent or reviewer.
pub fn command(pos: &[String], agent: bool) -> Res<(Value, String)> {
    match pos.get(1).map(|s| s.as_str()).unwrap_or("") {
        "" => {
            let all = reread::all();
            let said = if all.is_empty() { "No choice to reread.".into() } else {
                format!("{}\n\nYour answer to one: herdr-projects choix ok <id> <number>, or herdr-projects choix corriger <id> <number> \"<text>\"", all.iter().map(|(t, c)| words(t, c)).collect::<Vec<_>>().join("\n\n"))
            };
            Ok((Value::Array(all.iter().map(|(t, c)| json_of(t, c)).collect()), said))
        }
        "ok" => {
            let (Some(id), Some(n), None) = (pos.get(2), pos.get(3).and_then(|n| n.parse::<i64>().ok()), pos.get(4)) else { crate::fail!("choix ok needs a task and a choice's number: herdr-projects choix ok <id> <number>") };
            let by = who(agent)?;
            let (t, c) = reread::ok(id, n, by)?;
            Ok((json_of(&t, &c), format!("{}: choice {n} reread ({} → {}).", t.s("id"), c.s("question"), c.s("option"))))
        }
        "corriger" => {
            let (Some(id), Some(n), Some(_)) = (pos.get(2), pos.get(3).and_then(|n| n.parse::<i64>().ok()), pos.get(4)) else { crate::fail!("choix corriger needs a task, a choice's number and your words: herdr-projects choix corriger <id> <number> \"<text>\"") };
            let (t, c, said) = correct::correct(id, n, &pos[4..].join(" "), who(agent)?)?;
            Ok((json_of(&t, &c), said))
        }
        other => crate::fail!("choix does not know \"{other}\". Try: herdr-projects choix, herdr-projects choix ok <id> <number>, or herdr-projects choix corriger <id> <number> \"<text>\""),
    }
}
