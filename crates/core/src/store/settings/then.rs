//! The after-merge step's setting, `merge.then` (docs/merge-then.md): the commands run after a task merges, in order,
//! the paths its work must touch for them to run, the table of what each exit code makes of the task, whether a red
//! check on main holds them, and how long each may run. Only the repo's own `.herdr-projects.json` holds it: no `set`,
//! `unset` or task setting does, so a session cannot take the step away.
use super::values::{ms, NONE};
use crate::err::{Error, Res};
use crate::json::*;

pub const NAME: &str = "merge.then";
/// What an exit code makes of the task: done; failed and sent back to its agent; failed and told to you; waiting for
/// your OK (`irreversible`), told to you.
pub const OUTCOMES: [&str; 4] = ["done", "agent", "notify", "wait"];
const KEYS: [&str; 5] = ["commands", "paths", "codes", "mainRed", "timeout"];
const TIMEOUT: &str = "30m";

/// The step as the repo's file says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Then { pub commands: Vec<String>, pub paths: Vec<String>, pub codes: Vec<(i64, String)>, pub main_red_stops: bool, pub timeout_ms: i64 }
impl Then {
    /// What a command's end makes of the task. Stopped (no code), or a code the table does not name: told to you. 0 is
    /// done unless the table says otherwise.
    pub fn outcome(&self, code: Option<i32>) -> &str {
        let Some(c) = code else { return "notify" };
        match self.codes.iter().find(|(k, _)| *k == c as i64) { Some((_, o)) => o, None if c == 0 => "done", None => "notify" }
    }
    /// Whether a task whose work changed these files runs the step: with no paths named, every merge does.
    pub fn touches(&self, files: &[String]) -> bool { self.paths.is_empty() || files.iter().any(|f| self.paths.iter().any(|p| under(f, p))) }
}
fn under(file: &str, folder: &str) -> bool { file == folder || file.strip_prefix(folder).is_some_and(|r| r.starts_with('/')) }
fn bad<T>(name: &str, why: &str) -> Res<T> {
    Err(Error::refused(format!("{name} is none, or an object: {{\"commands\": [\"…\"], \"paths\": [\"db/migrations\"], \"codes\": {{\"0\": \"done\", \"10\": \"agent\", \"11\": \"notify\", \"12\": \"wait\"}}, \"mainRed\": \"run\", \"timeout\": \"30m\"}}. {why}")))
}
fn texts(name: &str, key: &str, v: &Value) -> Res<Vec<String>> {
    let all: Vec<Value> = match v { Value::String(_) => vec![v.clone()], Value::Array(a) => a.clone(), Value::Null => vec![], _ => return bad(name, &format!("{key} is a list of words.")) };
    let mut out = vec![];
    for x in all {
        let Value::String(s) = x else { return bad(name, &format!("{key} is a list of words.")) };
        if s.trim().is_empty() { return bad(name, &format!("{key} has an empty entry.")); }
        out.push(s.trim().to_string());
    }
    Ok(out)
}
/// The value as kept: `none`, or the object with every part said.
pub fn check(name: &str, v: &Value) -> Res<Value> {
    if let Value::String(s) = v { if s.trim().eq_ignore_ascii_case(NONE) { return Ok(json!(NONE)); } }
    let Some(o) = v.as_object() else { return bad(name, "") };
    if let Some(k) = o.keys().find(|k| !KEYS.contains(&k.as_str())) { return bad(name, &format!("\"{k}\" is no part of it.")); }
    let commands = texts(name, "commands", o.at("commands"))?;
    if commands.is_empty() { return bad(name, "It needs at least one command."); }
    let paths: Vec<String> = texts(name, "paths", o.at("paths"))?.into_iter().map(|p| p.trim_start_matches("./").trim_end_matches('/').to_string()).filter(|p| !p.is_empty()).collect();
    let mut codes = Obj::new();
    match o.at("codes") {
        Value::Null => {}
        Value::Object(c) => for (k, w) in c {
            let n: Option<i64> = k.parse().ok().filter(|n| (0..=255).contains(n) && k.bytes().all(|b| b.is_ascii_digit()));
            let Some(n) = n else { return bad(name, &format!("\"{k}\" in codes is no exit code (0 to 255).")) };
            let w = text(w).trim().to_lowercase();
            if !OUTCOMES.contains(&w.as_str()) { return bad(name, &format!("codes: {k} gives \"{w}\", not one of {}.", OUTCOMES.join(", "))); }
            codes.insert(n.to_string(), json!(w));
        },
        _ => return bad(name, "codes is an object of exit codes."),
    }
    let main_red = if o.at("mainRed").is_null() { "run".to_string() } else { text(o.at("mainRed")).trim().to_lowercase() };
    if !["run", "stop"].contains(&main_red.as_str()) { return bad(name, &format!("mainRed is run or stop, not \"{main_red}\".")); }
    let timeout = if o.at("timeout").is_null() { TIMEOUT.to_string() } else { text(o.at("timeout")).trim().to_lowercase() };
    if ms(&timeout) == 0 { return bad(name, &format!("timeout is a time with a unit (30m), not \"{timeout}\".")); }
    Ok(json!({ "commands": commands, "paths": paths, "codes": codes, "mainRed": main_red, "timeout": timeout }))
}
/// The step a kept value says; None for `none`, nothing, or a value that is not one.
pub fn of(v: &Value) -> Option<Then> {
    let v = check(NAME, v).ok()?;
    let o = v.as_object()?;
    let codes = o.at("codes").as_object().map(|c| c.iter().filter_map(|(k, w)| Some((k.parse().ok()?, text(w)))).collect()).unwrap_or_default();
    Some(Then { commands: strings(o.at("commands")), paths: strings(o.at("paths")), codes, main_red_stops: o.s("mainRed") == "stop", timeout_ms: ms(o.s("timeout")) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values() {
        let v = check(NAME, &json!({ "commands": "exit 10", "paths": ["./db/", "x.sql"], "codes": { "10": "Agent" } })).unwrap();
        assert_eq!(v, json!({ "commands": ["exit 10"], "paths": ["db", "x.sql"], "codes": { "10": "agent" }, "mainRed": "run", "timeout": "30m" }));
        let t = of(&v).unwrap();
        assert_eq!((t.outcome(Some(0)), t.outcome(Some(10)), t.outcome(Some(3)), t.outcome(None)), ("done", "agent", "notify", "notify"));
        assert!(t.touches(&["db/m.sql".into()]) && !t.touches(&["dbx/m.sql".into(), "y".into()]));
        assert_eq!(check(NAME, &json!("None")).unwrap(), json!("none"));
        for no in [json!({}), json!({ "commands": [] }), json!({ "commands": ["a"], "codes": { "x": "done" } }), json!({ "commands": ["a"], "codes": { "1": "maybe" } }), json!({ "commands": ["a"], "other": 1 }), json!({ "commands": ["a"], "mainRed": "wait" })] {
            assert!(check(NAME, &no).is_err(), "{no}");
        }
        assert!(of(&json!("none")).is_none());
    }
}
