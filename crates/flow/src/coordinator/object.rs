//! What a verb that says no object of its own aims at ("si l'envoi est refusé, réessaie", "relance sans attendre"), for
//! the guard on a coordinator's last message (aim.rs). The verb alone is said of anything: it counts as asked of the board
//! only when its own sentence, or the one right before, names something of the board (a task, its review, a merge). A page, a
//! form, a file is never the board's, and when it fails it is what is tried again ("si la page ne s'affiche pas, réessaie").
//! An order with nothing named near it ("Relance.") is read with the whole message.
use super::aim::{of_board, run_named, things};

/// What is on a screen or sent from it, and is no task.
const PAGE: &str = r"^(?:pages?|[ée]crans?|sites?|onglets?|navigateurs?|envois?|formulaires?|fichiers?|pdf|liens?|e-?mails?|t[ée]l[ée]chargements?|saisies?|photos?)$";
/// Those "la" may stand for; "le" stands for the others.
const PAGE_LA: &str = r"^(?:pages?|saisies?|photos?)$";
/// Is this word a thing of a screen (a page, a form, a file)?
pub(super) fn page(word: &str) -> bool { crate::re!(PAGE).is_match(word) }
/// Is it one that is put together with others, as a task is merged: "fusionne les deux fichiers"?
pub(super) fn merged(word: &str) -> bool { crate::re!(r"^(?:fichiers?|formulaires?|pdf|onglets?)$").is_match(word) }
/// Does the text name a page, a form, a file… that "le", "la" or "les" may stand for?
pub(super) fn page_named(s: &str, det: &str) -> bool { things(s, det).any(|w| page(w) && (det == "les" || crate::re!(PAGE_LA).is_match(w) == (det == "la"))) }
/// Does the text name a thing that is none of the board's: one that is run, or one of a screen?
fn elsewhere(s: &str) -> bool { ["le", "la", "les"].iter().any(|d| run_named(s, d) || page_named(s, d)) }
/// Does the text give a verb something of the board? An agent named only as the one who works on a page gives none.
pub(super) fn gives(s: &str) -> bool {
    s.split([',', ';', ':']).any(|c| of_board(c) && !(elsewhere(c) && !of_board(&crate::re!(r"\b(?:agents?|workers?|sessions?|coordinat\w*)\b").replace_all(c, " "))))
}
/// Is this clause the condition of what fails, said of a page, a form, a script… ("si l'envoi est refusé")?
fn fails(clause: &str) -> bool {
    crate::re!(r"^\s*(?:et |mais |puis )?(?:si|quand|lorsque|if|when)\b").is_match(clause)
        && crate::re!(r"\b(?:ne|refus\w*|[ée]chou\w*|bloqu\w*|plant\w*|erreurs?|coup[ée]\w*|expir\w*|fails?|failed|refused|rejected|not)\b|\bn'|n't\b").is_match(clause)
        && !crate::re!(r"\bplus\b|\bno longer\b|\banymore\b").is_match(clause)
        && (elsewhere(clause) || crate::re!(r"\b(?:the|this|your)\s+(?:pages?|sites?|forms?|files?|links?|uploads?|downloads?|scripts?)\b").is_match(clause))
        && !of_board(clause)
}
/// Does a verb with no object of its own aim at the board? `before` and `after`: what stands around it in its
/// sentence; `last`: the sentence right before.
pub(super) fn unsaid(before: &str, after: &str, last: Option<&str>) -> bool {
    let cut = |c: char| matches!(c, ',' | ';' | ':');
    let own = after.split(cut).next().unwrap_or("");
    let when = crate::re!(r"\b(?:si|quand|lorsque|if|when)\b").find(own).map_or("", |m| &own[m.start()..]);
    let ahead = before.trim_end().trim_end_matches(cut).rsplit(cut).next().unwrap_or("");
    if !of_board(own) && (fails(ahead) || fails(when)) { return false; }
    let sentence = format!("{before} , {after}");
    if gives(&sentence) || last.is_some_and(gives) { return true; }
    ["le", "la", "les"].iter().all(|d| things(&sentence, d).next().is_none()) && !last.is_some_and(elsewhere)
}
