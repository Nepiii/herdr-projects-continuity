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
/// either denied as a thing that happens ("sans relance", "aucune relance"), done by a business thing ("le camion
/// termine"), or acting on one when a third party does it ("qui relance le client", "la relance d'un client").
fn business(before: &str, after: &str) -> bool {
    // "relance-la", "approuve-le": it points at what was named before, a task as often as not.
    if after.starts_with('-') { return false; }
    let ahead = crate::re!(r"^[^,;:.?!]*").find(after).map_or("", |m| m.as_str());
    let ahead = ahead.split_whitespace().take(6).collect::<Vec<_>>().join(" ");
    let clause = crate::re!(r"[^,;:]*$").find(before).map_or("", |m| m.as_str());
    let behind = clause.split_whitespace().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
    if target(&ahead) || target(&behind) { return false; }
    let noun = crate::re!(r"(?:^|\s)(?:sans|aucune?|pas de|ni|without|no)\s*$").is_match(before);
    if noun || subject(&behind) { return true; }
    // A business object alone is not enough: "Approuve les messages ?", "Tu relances le dossier ?" may still aim at a
    // task named before ("on relance", "il faut relancer" may too). It is a business behaviour when a third party does
    // it ("une alerte qui relance le client", "il relance"), or as a noun no one is told to do ("la relance d'une facture").
    let other = crate::re!(r"(?:^|\s)(?:il|elle|ils|elles|qui|it|they|which|that)(?:\s+(?:ne|n'|le|la|les|l'|lui|leur|se|s'))*\s*$").is_match(clause);
    let named = crate::re!(r"(?:^|\s)(?:la|une|les|des|chaque|cette|seule)\s*$").is_match(before) && crate::re!(r"^\s*(?:de|d'|du|des)\b").is_match(after)
        && !crate::re!(r"\btu\b|\btoi\b|\bvous\b|\byou\b|-tu\b|\b(?:fais|faites|faire|lance|lancer|lances|do|run)\b").is_match(clause);
    (other || named) && object(after)
}
/// The business thing is what the verb acts on, right after it ("relance le client", "la relance d'une facture"): one
/// in a later part ("pour le client", "avec un message") says why or how, and the verb may still aim at a task.
fn object(after: &str) -> bool {
    let det = r"(?:de|d'|du|des|le|la|les|l'|un|une|au|aux|ce|cette|ces|cet|son|sa|ses|leur|leurs|the|a|an|its|their|chaque|tout|tous|toutes)";
    let Some(c) = regex::Regex::new(&format!(r"^\s*(?:{det}\s*){{1,2}}([\w-]+)(?:\s+([\w-]+))?")).ok().and_then(|r| r.captures(after)) else { return false };
    // The noun, or the word after an adjective before it ("le même client"), never past a word that starts a new part.
    thing(&c[1]) || c.get(2).is_some_and(|w| !crate::re!(r"^(?:pour|avec|par|à|chez|sur|for|with|to|by)$").is_match(&c[1]) && thing(w.as_str()))
}
/// The business thing does it, right before the verb ("le camion termine", "le client relance").
fn subject(behind: &str) -> bool { crate::re!(r"(?:^|\s)(?:le|la|les|l'|un|une|ce|cette|ces|son|sa|the|a|its)\s*[\w-]+\s*$").find(behind).is_some_and(|m| thing(m.as_str())) }
/// A task or the board: a task's id, its PR, review, check, CI, agent or session, a merge, the board.
pub(super) fn target(s: &str) -> bool {
    crate::re!(r"\b[a-z][a-z0-9]{1,5}-\d+\b|[a-z-]+/\d+\b|\bt[âa]ches?\b|\btasks?\b|\bboard\b|\bpr\b|pull request|\brevues?\b|\breviews?\b|\bchecks?\b|\bci\b|\bagents?\b|\bmerge\b|\bfusion\b|\bfix\b|\bworkers?\b|\bsessions?\b|\bbuild\b|\bbranche\b|\bbranch\b|\bcoordinat\w*").is_match(s)
}
/// A business thing a product acts on or about: a customer, an alert, a message, a truck…
fn thing(s: &str) -> bool {
    crate::re!(r"\b(?:clients?|alertes?|messages?|e?-?mails?|sms|camions?|chauffeurs?|conducteurs?|factures?|paiements?|rappels?|notifications?|fournisseurs?|commandes?|devis|utilisateurs?|prospects?|livraisons?|tourn[ée]es?|appels?|contrats?|dossiers?|rendez-vous|customers?|invoices?|payments?|reminders?|alerts?|drivers?|trucks?|users?|orders?|emails?|calls?)\b").is_match(s)
}
