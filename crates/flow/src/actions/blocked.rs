//! The structured question, recommendation and reasons of a blocked report.
use crate::err::Res;
use crate::json::*;

pub const FLAGS: &str = "--question \"<question, up to 80 characters, ending in ?>\" --suggest \"<one-line reply>\" --pourquoi \"<one reason, up to 100 characters>\"";
pub const INSTRUCTIONS: &str = "Write the fields yourself. Use one line per field, with visible text before the question's final ?. The question takes up to 80 characters, the recommendation must have visible text, and each of the one to three reasons must have visible text and at most 100 characters (repeat --pourquoi once per bullet).";
pub const RECOMMENDATION_RULE: &str = "Give the exact motif and use --suggest when you recommend an option. Use choix-code-local for a versioned change in this task's worktree and test-local for an isolated test with no external effects. If the board returns your recommendation, apply it, record the choice, reason and proof under ‘Choix faits sans Jean’ in the final report, and continue this turn. If the report says you are waiting, stop.";

#[derive(Debug)]
pub struct Question {
    text: String,
    reasons: Vec<String>,
}

fn line(value: &str) -> bool {
    !value.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

/// Treat whitespace and nonprinting formatting characters as blank on their own.
pub fn has_visible_text(value: &str) -> bool {
    crate::re!(r"[^\s\p{Default_Ignorable_Code_Point}\p{Cc}]").is_match(value)
}

impl Question {
    pub fn new(question: &str, suggest: &str, reasons: &[Value]) -> Res<Self> {
        Self::with_suggestion(question, Some(suggest), reasons)
    }
    pub fn with_suggestion(question: &str, suggest: Option<&str>, reasons: &[Value]) -> Res<Self> {
        let q = question.trim();
        if !line(question) || q.chars().count() > 80 || !q.strip_suffix('?').is_some_and(has_visible_text) {
            crate::fail!("--question: write one line of at most 80 characters with visible text before the final ?.");
        }
        if suggest.is_some_and(|s| !valid_suggestion(s)) {
            crate::fail!("--suggest: give the reply you recommend as visible text on one line.");
        }
        if !(1..=3).contains(&reasons.len()) {
            crate::fail!("--pourquoi: give 1 to 3 reasons, repeating --pourquoi for each bullet.");
        }
        let mut bullets = Vec::new();
        for reason in reasons {
            let bullet = reason.as_str().unwrap_or("");
            if !line(bullet) || !has_visible_text(bullet) || bullet.trim().chars().count() > 100 {
                crate::fail!("--pourquoi: give each bullet as visible text on one line of at most 100 characters.");
            }
            bullets.push(bullet.trim().to_string());
        }
        Ok(Self { text: q.into(), reasons: bullets })
    }
    pub fn saved(&self, r: &super::filing::Report, msg: &Value, at: i64, version: i64) -> Value {
        json!({ "text": self.text, "msg": msg, "motif": r.motif, "pourquoi": self.reasons, "at": at, "version": version })
    }
    pub fn text(&self) -> &str { &self.text }
}

pub(super) fn valid_suggestion(s: &str) -> bool { line(s) && has_visible_text(s) }

/// The current decision, from a saved task or its displayed row. Legacy reports have no bullets.
pub fn active(t: &Obj) -> Option<&Value> {
    let question = t.at("question");
    let raw = t.get("raw").and_then(Value::as_str).unwrap_or_else(|| t.s("msg"));
    (t.s("stage") == "asks" && !t.b("archivedAt") && !t.b("dropped") && t.s("kind") != "other"
        && question.s("msg") == raw && !question.arr("pourquoi").is_empty()).then_some(question)
}
