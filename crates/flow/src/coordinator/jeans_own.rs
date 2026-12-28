//! What only Jean can give on a task, read from the task's state (never from a message's words): a yes the board refuses
//! a coordinator (a risky task whose risk review does not let it, a task stopped at its tokens, a plan or a pick that waits
//! for Jean, a task whose autopilot retries are used), and how Jean gives it (`means`: the key of the board, or the
//! command typed in Jean's own terminal, docs/who-speaks.md). The guard on a coordinator's messages (ask_guard.rs) never
//! holds back a sentence that asks Jean for one of these (`only_jean`), nor the answer to what Jean asked in the same turn
//! (`answers`).
use crate::board::keys::key_name;
use crate::finish::over_check;
use crate::json::*;
use crate::store::tasks::{find, Task};
use std::path::Path;

/// Why only Jean can act on this task now, read from its state: None when a coordinator under `approve.coordinator yes`
/// may do it itself.
pub fn why(t: &Task) -> Option<&'static str> {
    if t.b("archivedAt") { return None; }
    if t.s("stage") == "approval" && !crate::risk_class::ordinary(t) && crate::finish::risk_review::jeans(t).is_some() { return Some("risk"); }
    if over_check::for_jean(t) { return Some("risk"); }
    if crate::limits::budget::stopped(t) { return Some("limits"); }
    if crate::actions::plan::approvable(t) { return Some("plan"); }
    if t.s("stage") == "pick" { return Some("pick"); }
    if retries_used(t) { return Some("autopilot"); }
    None
}
/// The tasks a text names, by their id (`DEMO-118` or `repo/118`), as the board can find them.
fn named(text: &str) -> Vec<Task> {
    crate::re!(r"\b[A-Za-z][A-Za-z0-9]{1,5}-\d+\b|\b[\w.-]+/\d+\b").find_iter(text).filter_map(|m| find(m.as_str()).or_else(|_| find(&m.as_str().to_uppercase())).ok()).collect()
}
/// What the board refuses the coordinator on a task, for each reason of `why`: the actions only Jean gives there.
fn reserved(why: &str) -> &'static [&'static str] {
    match why { "risk" | "plan" => &["approve"], "pick" => &["pick", "approve"], "limits" => &["retry", "finish"], _ => &["retry", "review"] }
}
/// The tasks a sentence is about: those it names, or, when it names none, those the message names.
fn about(sentence: &str, message: &str) -> Vec<Task> { let own = named(sentence); if own.is_empty() { named(message) } else { own } }
/// The actions a sentence asks for on a task: those its words name and those of the keys it names (what the key does on
/// that task, as the board's yes does: actions.rs `yes`); when it names none, those of the whole message.
fn asked(sentence: &str, message: &str, t: &Task) -> Vec<&'static str> {
    let of = |s: &str| {
        let s = s.to_lowercase();
        // The board's own words quoted ("« its risk review (effort high) found the risks not handled »") ask nothing:
        // only the keys named in them are read, and a command quoted for Jean to type.
        let mut a = actions(&crate::re!(r#"«[^»]*»|"[^"]*"|“[^”]*”"#).replace_all(&s, |c: &regex::Captures| if c[0].contains("herdr-projects ") { c[0].to_string() } else { " ".into() }));
        if super::ask_guard::names_key(&s, crate::board::keys::K::Yes) { a.push(match t.s("stage") { "approval" | "plan" => "approve", "pick" => "pick", _ if crate::limits::run::stopped_at_limit(t) => "finish", _ => "retry" }); }
        if super::ask_guard::names_key(&s, crate::board::keys::K::SendBack) { a.push(if crate::limits::run::stopped_at_limit(t) { "retry" } else { "review" }); }
        if super::ask_guard::names_key(&s, crate::board::keys::K::NextAttempt) { a.push("pick"); }
        a
    };
    let own = of(sentence);
    if own.is_empty() { of(message) } else { own }
}
/// This sentence of the message asks Jean only for what the board refuses the coordinator: on every task it is about,
/// only the actions reserved to Jean there (sending the work back stays the coordinator's). One ordinary task among them,
/// or one action the coordinator may do, and it is the coordinator's to do.
pub fn only_jean(sentence: &str, message: &str) -> bool {
    let tasks = about(sentence, message);
    !tasks.is_empty() && tasks.iter().all(|t| why(t).is_some_and(|w| { let a = asked(sentence, message, t); !a.is_empty() && a.iter().all(|x| reserved(w).contains(x)) }))
}
/// How Jean gives it: the key of the board on the task, or the command typed in a terminal of Jean's own, written so
/// that it runs from root's terminal of the machine too, where `herdr-projects` is on no PATH (`run_as`).
pub fn means(t: &Task, why: &str) -> String {
    let (id, yes, back) = (t.s("id"), key_name("yes"), key_name("sendBack"));
    let (key, command) = match why {
        "pick" => (format!("{yes} on the attempt Jean keeps"), format!("herdr-projects pick {id} <letter>")),
        "limits" => (format!("{yes} takes it as it is, {back} carries on"), format!("herdr-projects finish {id}, or herdr-projects retry {id}")),
        "autopilot" => (format!("{yes} or {back}"), format!("herdr-projects retry {id}")),
        // Over the board's failed check: with a reason, which no key of the board asks for.
        "risk" if over_check::stopped(t) || over_check::owed(t) => (String::new(), over_check::command(id)),
        _ => (format!("{yes} (Approve)"), format!("herdr-projects approve {id}")),
    };
    let on_board = if key.is_empty() { String::new() } else { format!("on the board, {key} on {id}, or ") };
    let verb = command.split(", or ").next().unwrap_or(&command).trim_start_matches("herdr-projects ");
    format!("Jean gives it {on_board}by typing {command} in a terminal of Jean's own: one that is no agent's session (not a shell of Claude Code or Codex, nor a command run without a terminal), else the board takes it as a session's and refuses it. {}", run_as(verb))
}
/// Where the command is for Jean's own terminal: herdr-projects is on no PATH of root's, so from root's terminal of the
/// machine it runs as the board's user, by its full path. `verb`: what follows `herdr-projects` ("approve DEMO-12").
pub fn run_as(verb: &str) -> String {
    let full = crate::flow::send::launcher_file().display().to_string();
    let user = owner(&crate::store::files::data_dir()).or_else(|| std::env::var("USER").ok()).filter(|u| !u.is_empty() && u != "root").unwrap_or_else(|| "agent".into());
    format!("From root's terminal of the machine, where herdr-projects is not on the PATH: sudo -u {user} -i {full} {verb}; in {user}'s own terminal: {full} {verb}")
}
/// The user who owns this folder: the board's user, whoever runs the command.
fn owner(dir: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let uid = std::fs::metadata(dir).ok()?.uid();
    // SAFETY: getpwuid's record is read at once, before any other call could overwrite it.
    unsafe { let pw = libc::getpwuid(uid); if pw.is_null() { None } else { std::ffi::CStr::from_ptr((*pw).pw_name).to_str().ok().map(String::from) } }
}
/// The autopilot of a coordinator that looks after this task used its retries of it: the task is the human's now.
fn retries_used(t: &Task) -> bool {
    use crate::autopilot::{all, record};
    let socket = crate::herdr::cli::current_socket();
    let repo = if t.b("repo") { t.t("repo") } else { t.s("id").split('/').next().unwrap_or("").to_string() };
    let id = t.s("id");
    [super::co::Co::project(&socket, &repo), super::co::Co::machine(&socket), super::co::Co::top(&socket)].iter().any(|co| {
        let ap = record::get(co);
        let n = all::retries(&ap, id);
        ap.b("on") && (all::spent(&ap, id) || (n > 0 && n >= record::count(co, "autopilot.retries")))
    })
}
/// Jean's own words that start the turn this conversation ends with: None when the turn was started by the board.
fn prompt(file: &Path) -> Option<String> {
    let rows = crate::agents::read_turn::tail_lines(file, crate::agents::read_turn::TAIL).ok()?;
    let p = rows.iter().filter(|e| !e.b("isSidechain") && !e.b("isMeta") && e.s("type") == "user").filter_map(|e| {
        let c = e.at("message").at("content");
        c.as_str().map(String::from).or_else(|| c.as_array().filter(|a| a.iter().any(|b| b.s("type") == "text")).map(|a| a.iter().filter(|b| b.s("type") == "text").map(|b| b.t("text")).collect::<Vec<_>>().join("\n")))
    }).filter(|p| !held_word(p)).next_back()?; // the hook's or the board's word back is no new turn
    (!p.trim_start().to_lowercase().starts_with(&super::task_news::WORDS.to_lowercase())).then_some(p)
}
/// The word back of the guard to the coordinator, by its Stop hook or typed by the board (held.rs): no words of Jean's.
fn held_word(p: &str) -> bool {
    let p = p.trim_start();
    (p.starts_with("Stop hook feedback:") || p.starts_with(super::task_news::WORDS)) && p.contains(super::ask_guard::HELD)
}
/// The action of the board Jean tried and that failed, pasted in Jean's words: a board command on a task, and what the
/// terminal answered ("herdr-projects: command not found", "not allowed", "refused"). The answer to it is how to do it.
pub fn tried(prompt: &str) -> Option<&'static str> {
    let p = prompt.to_lowercase();
    let c = crate::re!(r"herdr-projects(?:\s+--?[\w.-]+)*\s+(approve|retry|review|finish|pick|tell)\s+\S").captures(&p)?;
    if !crate::re!(r"not found|introuvable|no such file|permission denied|not allowed|n'est pas autoris|refus|was not|error|erreur|[ée]chou|failed|sorry|unknown user|marche pas|fonctionne pas|passe pas|does(?:n't| not) work|did(?:n't| not) work").is_match(&p) { return None; }
    actions(&c[1]).first().copied()
}
/// The actions of the board a text names: approve, retry, send back, finish, pick, tell.
fn actions(text: &str) -> Vec<&'static str> {
    let t = text.to_lowercase().replace('’', "'");
    [("approve", crate::re!(r"approu?v|\bvalid|fusionn|\bmerg|\baccept")), ("retry", crate::re!(r"relanc|\bretry|r[ée]essa|carry on")),
     ("review", crate::re!(r"renvo|send (?:it |this )?back|\breview\b|\bfix\b")), ("finish", crate::re!(r"\btermin(?:e|es|ez|er|é|ée)\b|\bfinish|\bfinir|tel quel|as it is")),
     ("pick", crate::re!(r"\bpick|\bchoisi|\bgarde[rsz]?\b|\bkeep")), ("tell", crate::re!(r"\btell\b|transmet"))]
        .into_iter().filter(|(_, r)| r.is_match(&t)).map(|(a, _)| a).collect()
}
/// This message answers what Jean asked in the turn: Jean asked how to do an action of the board on a task ("donne-moi la
/// commande pour approuver DEMO-12", "how do I approve it"), or pasted the try of one that failed (`tried`), and every ask of the message is for that action (by its
/// words, or the key it names, or the command of the message it points at) on a task, Jean's named one if any. Never held back.
pub fn answers(file: &Path, message: &str) -> bool {
    let Some(p) = prompt(file) else { return false };
    let Some(wanted) = asks_how(&p).or_else(|| tried(&p)) else { return false };
    let theirs: Vec<String> = named(&p).into_iter().map(|t| t.t("id")).collect();
    let all = super::ask_guard::asks_all(message);
    !all.is_empty() && all.iter().all(|s| {
        let tasks = about(s, message);
        !tasks.is_empty() && tasks.iter().all(|t| { let a = asked(s, message, t); !a.is_empty() && a.iter().all(|x| *x == wanted) && (theirs.is_empty() || theirs.contains(&t.t("id"))) })
    })
}
/// The action of the board Jean's words ask how to do, on a task: the verb right after "comment je fais pour", "how do I",
/// "la commande pour", …, followed by nothing, a pronoun or a task, and then by nothing but the board ("how do I read the
/// review?", "comment je relance le serveur ?", "how do I approve it in Slack?" ask nothing of the board). Neither the board's own words ("Board: …") nor the Stop hook's word back are
/// Jean's (`prompt` passes over them).
pub fn asks_how(prompt: &str) -> Option<&'static str> {
    let p = prompt.trim_start().to_lowercase().replace('’', "'");
    let how = crate::re!(r"(?:\bcomment\s+(?:est-ce qu'(?:on|je)\s+)?(?:(?:je|on|tu|puis-je|dois-je|peut-on|peux-tu)\s+|j')?(?:(?:peux|peut|dois|vais|fais|fait|faire|pourrais)\s+)?(?:pour\s+)?|\bhow\s+(?:do|can|should|would)\s+(?:i|we)\s+|\bhow\s+to\s+|\bdonne[sz]?(?:[- ]?(?:moi|nous))?\s+(?:la|une|le)\s+(?:commande|touche|moyen|raccourci)\s+(?:pour|de|d')\s*|\b(?:quelle|la)\s+(?:commande|touche)\s+(?:pour|qui)\s+|\bgive me the (?:command|key)\s+(?:to|for)\s+|\b(?:what|which)\s+(?:command|key)\b[^.?!]*?\bto\s+|\bno way to\s+|\bi (?:cannot|can't|can not)\s+)(l'|(?:la|le|les)\s+)?([a-zàâçéèêëîïôûù]+(?:\s+back)?)([^.?!]*)");
    how.captures_iter(&p).find_map(|c| {
        let verb = c.get(2)?.as_str();
        let act = *actions(verb).first()?;
        // A verb of the board, but only the word itself ("approve", "relancer"), not a word that holds it.
        if !crate::re!(r"^(?:approu?v|valid|fusionn|merg|relanc|retry|r[ée]essa|renvo|send back|termin|finish|finir|pick|choisi|garde|keep)").is_match(verb) { return None; }
        let rest = c.get(3).map(|m| m.as_str().trim()).unwrap_or("");
        // Its object: a pronoun before the verb, or nothing, a pronoun or a task after it.
        let object = crate::re!(r"^(?:[a-z][a-z0-9]{1,5}-\d+|[\w.-]+/\d+|it\b|this\b|that\b|them\b|[çc]a\b|cela\b|la t[âa]che|cette t[âa]che|ma t[âa]che|the task|this task|la revue|sa revue|its review|la pr\b|the pr\b|le plan|the plan|la tentative|the attempt)");
        let tail = if c.get(1).is_some() { rest } else if act == "review" && rest.starts_with("the review") { &rest["the review".len()..] } else { object.find(rest).map(|m| &rest[m.end()..]).unwrap_or(rest) };
        // After it, only the board itself or a word of politeness: another place ("sur Jira", "in Slack", "this
        // branch") makes it a question about something else.
        let on_board = crate::re!(r"^(?:(?:dans|sur|depuis|avec|on|in|from|with)\s+(?:le |the )?(?:board|herdr-projects)|maintenant|now|moi-m[êe]me|myself|stp|svp|please|du coup|alors|then)?\s*$");
        on_board.is_match(tail.trim()).then_some(act)
    })
}
