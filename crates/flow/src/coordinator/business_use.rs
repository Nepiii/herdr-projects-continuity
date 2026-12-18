//! The verbs of the board said of a business rule, left out before the guard on a coordinator's last message reads a
//! sentence (ask_guard.rs): "relance", "approuve", "termine"… count as an action of the board only when they aim at a
//! task or the board (a task's id, its PR, review, check or agent, a merge). Said of a product's own behaviour ("une
//! seule alerte, sans relance", "la relance d'un client", "le camion termine sa tournée"), with no such target near
//! them, they ask nothing of the board: the word is taken out of the sentence, the rest is read as before.

/// The sentence (lower case) without the verbs of the board it uses for a business behaviour; else as it is.
pub fn left_out(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut from = 0;
    for m in crate::re!(r"\b(?:relanc\w*|r[ée]essa\w*|renvo\w*|approuv\w*|fusionn\w*|termin\w*|retry|approve|review|fix|finish|merge|re-?run)\b").find_iter(s) {
        if business(&s[..m.start()], &s[m.end()..]) {
            out.push_str(&s[from..m.start()]);
            from = m.end();
        }
    }
    out.push_str(&s[from..]);
    out
}
/// Is the word between `before` and `after` used for a business behaviour: no task or board target beside it, and
/// either denied as a thing that happens ("sans relance", "aucune relance") or said of a business thing ("relance d'un client", "le camion termine").
fn business(before: &str, after: &str) -> bool {
    // "relance-la", "approuve-le": it points at what was named before, a task as often as not.
    if after.starts_with('-') { return false; }
    let ahead = crate::re!(r"^[^,;:.?!]*").find(after).map_or("", |m| m.as_str());
    let ahead = ahead.split_whitespace().take(6).collect::<Vec<_>>().join(" ");
    let clause = crate::re!(r"[^,;:]*$").find(before).map_or("", |m| m.as_str());
    let behind = clause.split_whitespace().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
    if target(&ahead) || target(&behind) { return false; }
    let noun = crate::re!(r"(?:^|\s)(?:sans|aucune?|pas de|ni|without|no)\s*$").is_match(before);
    noun || thing(&ahead) || thing(&behind)
}
/// A task or the board: a task's id, its PR, review, check, CI, agent or session, a merge, the board.
fn target(s: &str) -> bool {
    crate::re!(r"\b[a-z][a-z0-9]{1,5}-\d+\b|[a-z-]+/\d+\b|\bt[âa]ches?\b|\btasks?\b|\bboard\b|\bpr\b|pull request|\brevues?\b|\breviews?\b|\bchecks?\b|\bci\b|\bagents?\b|\bmerge\b|\bfusion\b|\bworkers?\b|\bsessions?\b|\bbuild\b|\bbranche\b|\bbranch\b|\bcoordinat\w*").is_match(s)
}
/// A business thing a product acts on or about: a customer, an alert, a message, a truck…
fn thing(s: &str) -> bool {
    crate::re!(r"\b(?:clients?|alertes?|messages?|e?-?mails?|sms|camions?|chauffeurs?|conducteurs?|factures?|paiements?|rappels?|notifications?|fournisseurs?|commandes?|devis|utilisateurs?|prospects?|livraisons?|tourn[ée]es?|appels?|contrats?|dossiers?|rendez-vous|customers?|invoices?|payments?|reminders?|alerts?|drivers?|trucks?|users?|orders?|emails?|calls?)\b").is_match(s)
}
