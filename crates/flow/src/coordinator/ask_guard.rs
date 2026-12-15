//! The guard on a coordinator's last message: under `approve.coordinator yes`, a message that asks the human to do
//! something on the board the coordinator can do itself (a key of the board such as the one that sends a task back, a
//! board command to type, "approve it", "relance-la") is held back before the human reads it, and the coordinator is
//! told to do it itself. Run by a Claude Code coordinator's Stop hook (`coordinator-guard`, given at its start by
//! pump.rs), so it holds whatever the model does with its rules (rules_yes.rs). A message that asks the human for a real
//! decision (it cannot be undone, it costs, a business question) passes, and so does one that only says what was done.
//! It judges each sentence: one that names an action of the board and asks the human for it. A sentence that says what
//! the coordinator did ("j'ai exécuté board retry DEMO-129 après ta validation", "c'est fait") or did not do ("je n'ai pas
//! forcé la fusion"), what an agent does ("l'agent met sa branche à jour, lance la CI, puis termine pour la revue"), or
//! that nothing is asked ("n'a pas besoin de ta décision") asks nothing, nor one that only describes the human's part, a
//! rule or a fix ("la façon dont tu approuves une tâche qui n'appartient qu'à toi", described_left_out); and once the
//! hook held a message back in a turn, the message it writes after running a board command passes (`let_through`).
use crate::board::keys::{chord, K};
use crate::json::*;
use std::path::Path;

/// The keys that act on a task: asking the human to press one is asking for an action of the board.
const TASK_KEYS: [K; 8] = [K::Yes, K::Suggested, K::SendBack, K::NextAttempt, K::Delegate, K::Stop, K::Archive, K::PutBack];
/// The first words of what the coordinator is told: also how the board knows the hook's word back (held.rs).
pub const HELD: &str = "Held back by the board: the human did not get this message.";

/// The sentence of this message that asks the human for an action of the board, if one does. Kept by message: the
/// board reads each coordinator's last messages again every two seconds, and reading one is many patterns.
pub fn asks_board_action(message: &str) -> Option<String> {
    static KEPT: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, Option<String>>>> = std::sync::LazyLock::new(Default::default);
    if let Some(a) = KEPT.lock().ok().and_then(|k| k.get(message).cloned()) { return a; }
    let a = read_asks(message);
    if let Ok(mut k) = KEPT.lock() { if k.len() >= 512 { k.clear(); } k.insert(message.to_string(), a.clone()); }
    a
}
fn read_asks(message: &str) -> Option<String> { asks_all(message).into_iter().next() }
/// Every sentence of this message that asks the human for an action of the board, lower case.
pub fn asks_all(message: &str) -> Vec<String> {
    let all = sentences(message);
    // Read on the whole message: the task, or the command, may stand in another sentence or block than the request.
    let whole = all.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>().join("\n");
    let about_task = crate::re!(r"\b[a-z][a-z0-9]{1,5}-\d+\b|[a-z-]+/\d+\b|\bt[âa]ches?\b|\btasks?\b|\brevue\b|\breview\b|\bboard\b").is_match(&whole);
    let command_shown = all.iter().any(|(s, _)| command(s) || key_named(s));
    all.iter().filter(|(s, q)| asks(&after_yours_left_out(&own_step_left_out(s, *q)), *q, about_task, command_shown)).map(|(s, _)| s.clone()).collect()
}
/// The sentence for which this message is held back: one that asks the human for an action of the board, unless every
/// task it is about is one only Jean can act on now, by its state (jeans_own.rs): that ask is Jean's to answer. Each
/// sentence is judged on its own, so an ask about an ordinary task beside it is still held back.
pub fn held_back(message: &str) -> Option<String> {
    asks_board_action(message)?;
    asks_all(message).into_iter().find(|s| !super::jeans_own::only_jean(s, message))
}
/// A board command written out, flags before its verb too.
fn command(s: &str) -> bool { crate::re!(r"(?:herdr-projects|\bboard)(?:\s+--?[\w.-]+)*\s+(?:retry|review|fix|approve|finish|tell|delegate)\b").is_match(s) }
/// The sentence without the coordinator's own next step, announced after the question ("… before I run board tell
/// DEMO-129"): that action is its own, not one asked of the human. It ends at a comma, so what follows is still read.
fn own_step_left_out(s: &str, question: bool) -> String {
    // Its own step said on its own ("Ensuite je lance board tell DEMO-129.", "Je lancerai …"): not a question, so no ask.
    if !question && crate::re!(r"^\(?\s*(?:(?:ensuite|puis|apr[èe]s|then|next|after that)\s*,?\s*)?(?:je (?:la |le |les |l')?|j'|i (?:will |'ll )?)(?:lance|lancerai|relance|relancerai|renvoie|renverrai|approuve|approuverai|transmets|transmettrai|envoie|enverrai|fais|ferai|passe|passerai|run|send|approve|retry)\b").is_match(s)
        && !key_named(s) && !crate::re!(r"\btu\b|\byou\b").is_match(s) { return String::new(); }
    // In brackets or after a joining word ("… before I run board tell DEMO-129"), never "je te laisse" (that one asks).
    crate::re!(r"(?:\(\s*|\b(?:avant que|apr[èe]s que|puis|ensuite|pour que|d[èe]s que|une fois que|then|before|after|once)\s*,?\s*)(?:je (?:te |t')?|j'|i |i'll |i will )[^?;,)]*\)?").replace_all(s, |c: &regex::Captures| if crate::re!(r"je te |je t'").is_match(&c[0]) { c[0].to_string() } else { String::new() }).to_string()
}
/// The sentence without what someone else does once the human gave their part ("Après ton approbation, la session du
/// bloc 2 lance la migration, puis termine le build DEMO-169"): those verbs are that one's. Kept when the human is in it.
fn after_yours_left_out(s: &str) -> String {
    crate::re!(r"(\b(?:apr[èe]s|une fois|d[èe]s|after|once)\s+(?:ton|ta|tes|your)\s+[\w'-]+)\s*,\s*(?:(?:la |l'autre |cette |une |sa |son |le |the |its |their )?(?:session|agent|bloc|coordinateur|worker)\b|(?:il|elle|ils|elles|he|she|it|they)\s|[a-z][a-z0-9]{1,5}-\d+\b)[^;:]*")
        .replace_all(s, |c: &regex::Captures| if still_yours(&c[0][c[1].len()..]) { c[0].to_string() } else { c[1].to_string() }).to_string()
}
/// What follows the human's step still asks them: it names them, a key, an order after a comma ("…, approuve
/// maintenant") or with its object ("approuve-le"), or a thing still to do ("DEMO-12 est à approuver").
fn still_yours(rest: &str) -> bool {
    // An order after a comma is the human's: the first part only is said of the one named ("la session … lance …").
    key_named(rest) || rest.split(',').skip(1).any(board_order) || crate::re!(r"\btu\b|\btoi\b|\byou\b|\b\w+-(?:la|le|les|moi|z)\b|\b[àa] (?:approuver|valider|relancer|renvoyer|fusionner|terminer|r[ée]essayer)\b|il te fau|de ta part|[àa] toi\b").is_match(rest)
}
/// What is at stake beyond the board: a real decision of the human's.
fn at_stake(s: &str) -> bool { crate::re!(r"producti|irr[ée]versib|tiers|/message|factur|devis|€|euros?\b|secret|\broot\b|r[èe]gle(?:s)? m[ée]tier|business rule|third part|undone|money|co[ûu]t").is_match(s) }
/// `about_task`: the message names a task (its id, the task, its review, the board); `command_shown`: it writes out a
/// board command, which a sentence may point at ("run this command").
fn asks(s: &str, question: bool, about_task: bool, command_shown: bool) -> bool {
    let firm = key_named(s) || command(s);
    // (Not its past participle: "j'ai relancé" says what was done.)
    let word = crate::re!(r"\b(?:relanc(?:e|er|es|ez|erai|era)|r[ée]essa(?:ie|ies|yer|yez|ierai)|renvoi[es]?|renvoyer|renvoyez|renvoie[sz]|approuv(?:e|er|es|ez|erai|era)|fusionn(?:e|er|es|ez|erai|era)|termin(?:e|er|es|ez)|retry|approve|re-?run|send (?:it |this )?back)\b").is_match(s) && about_task;
    // An order that names the board's verb as a thing to start: "Lance fix.", "Fais un retry.", "Run review.".
    let word = word || (about_task && crate::re!(r"\b(?:lance[rsz]?|fais|faire|run|start)\s+(?:un |une |le |la |the |a )?(?:retry|fix|review|finish|tell|approve|delegate)\b").is_match(s));
    // A sentence that points at a command or a key written elsewhere in the message, with the gesture to make.
    let pointing = command_shown && crate::re!(r"\b(?:ex[ée]cut|lance|tape|copie|colle|appuie|appuy|run|type|paste|execute|press|hit)").is_match(s)
        && crate::re!(r"\b(?:cette commande|la commande|ces commandes|ceci|ci-dessous|ci-apr[èe]s|indiqu[ée]e?|raccourci|touche|this|these|below|shortcut|the key|the command)\b").is_match(s);
    if !(firm || word || pointing) { return false; }
    // "N'a pas besoin de ta décision", "rien à faire": that clause asks nothing; what else the sentence says is read.
    if no_longer(s) { let rest = no_longer_left_out(s); return rest != s && !rest.is_empty() && !no_longer(&rest) && asks(&rest, question, about_task, command_shown); }
    if !request(s, question) { return false; }
    // What it did, said as done: passes unless the same sentence still asks something of the human.
    if !question && report(s) && !request(&past_given_left_out(s), false) { return false; }
    // A question about production, money or a business rule is a real decision; so is an open one ("which retention
    // do you want?"), unless it names a key to press.
    if question && at_stake(s) { return false; }
    if question && !key_named(s) && crate::re!(r"^(?:et |mais |alors |donc )?(?:quel(?:le)?s?|combien|lequel|laquelle|lesquel(?:le)?s|which|what|how (?:many|much|long))\b").is_match(s) { return false; }
    firm || pointing || !at_stake(s)
}
/// Does the sentence name one of the task keys, written as people write a chord (`Ctrl+R`, `ctrl-r`, `^R`)?
fn key_named(s: &str) -> bool { TASK_KEYS.iter().any(|id| names_key(s, *id)) }
/// Does the sentence (lower case) name this key?
pub fn names_key(s: &str, id: K) -> bool {
    let c = chord(id);
    let Some(k) = c.strip_prefix("ctrl+").filter(|k| k.chars().count() == 1) else { return false };
    regex::Regex::new(&format!(r"(?:\b(?:ctrl|control|ctl)\s*[-+ ]\s*|\^){}\b", regex::escape(k))).map(|r| r.is_match(s)).unwrap_or(false)
}
/// Is it said to the human, for them to do: a question, a request to them, or an order.
fn request(s: &str, question: bool) -> bool {
    let s = &described_left_out(s);
    question
        || crate::re!(r"il te fau|il faudra|il faut que tu|de ta part|\bton geste|\bton (?:ctrl|\^)|attend(?:s|ent)? (?:ton|ta|tes) |apr[èe]s (?:ton|ta) |d[èe]s que tu|quand tu|\btu (?:peux|dois|devras)\s+(?:\w+\s+)?(?:faire|lancer|relancer|renvoyer|appuyer|taper|approuver|fusionner|s[ée]lectionner|cliquer)\b|\btu (?:fais|appuies|tapes)\b|peux-tu|pourrais-tu|veux-tu|[àa] toi\b|de ton c[ôo]t[ée]|je te laisse|please|can you|could you|you (?:need|have|must|can|should) (?:to )?(?:run|press|type|approve|retry|hit|merge|send)\b|do you want|your (?:ctrl|\^)").is_match(s)
        || crate::re!(r"\b(?:approuve|relance|lance|fais|fusionne|tape|appuie|s[ée]lectionne)-(?:la|le|les|moi|z)\b").is_match(s)
        // "Tu relances DEMO-24", "tu la relances", "dont tu approuves la revue": said to the human with the task to act
        // on. Without it ("la façon dont tu approuves", "tu approuves une tâche depuis la notification"), it says how
        // they act from now on.
        || crate::re!(r"\btu (?:(?:la|le|les) |l')(?:lances|relances|renvoies|approuves|fusionnes|termines|r[ée]essaies)\b|\btu (?:lances|relances|renvoies|approuves|fusionnes|termines|r[ée]essaies)\s+(?:[a-z][a-z0-9]{1,5}-\d+\b|(?:la|le|les|sa|son|ses|cette|ce|ces)\s|l')").is_match(s)
        || crate::re!(r"(?:^|[,:;]\s*|\b(?:puis|et|ensuite|alors|then|and|now|maintenant)\s*,?\s*)(?:fais|appuie|tape|s[ée]lectionne|clique|approuve|relance|lance|renvoie|r[ée]essaie|termine|fusionne|press|hit|type|run|select|click|approve|retry)\b").is_match(&others_left_out(s))
        || crate::re!(r"^(?:ctrl|control|ctl|\^)").is_match(s) // a bare "Ctrl+R on DEMO-95"
        // An order after a comma, whatever words stand before its verb ("…, maintenant relance la revue").
        || crate::re!(r"[,:;]").split(s).skip(1).any(board_order)
}
/// The sentence without what only describes the human's part, so that it asks nothing by itself: what is theirs alone ("qui n'appartient qu'à toi", "réservée à toi"), a clause of
/// cause or aim said of someone else ("parce qu'il attend ton accord", "pour que la garde ne te demande plus"), and the
/// rule of when it is theirs ("quand c'est vraiment à toi, …"). What still asks stays: "il ne reste qu'à toi de
/// relancer", a clause of cause said to them ("parce que tu dois relancer"), and what follows the rule.
fn described_left_out(s: &str) -> String {
    let s = crate::re!(r"\bqu'[àa] toi\b(\s*d(?:e\b|'))?|\br[ée]serv[ée]e?s?\s+[àa] toi\b").replace_all(s, |c: &regex::Captures| if c.get(1).is_some() { c[0].to_string() } else { String::new() });
    let s = crate::re!(r"\b(?:(?:parce |puis|pour |afin )qu(?:e\b|')|car\b)\s*[^,;:]*").replace_all(&s, |c: &regex::Captures| {
        if crate::re!(r"\btu\b|\btoi\b|te fau|-(?:la|le|les|moi|z)\b").is_match(&c[0]) { c[0].to_string() } else { String::new() }
    });
    crate::re!(r"\b(?:quand|lorsque|si|chaque fois que)\s+(?:c'est|ce sera|il est)\s+(?:vraiment |bien |r[ée]ellement )?[àa] toi\b").replace_all(&s, "").to_string()
}
/// The sentence without what is said of someone else, an agent or a task, at the start of a clause ("L'agent met sa
/// branche à jour, lance la CI, puis termine pour la revue", "Il relance la CI"): those verbs are that one's, not orders
/// to the human. After a comma, a verb of the board is that one's only on its own work (the CI, its tests, its branch,
/// "pour la revue"): any other ("L'agent s'est arrêté, relance la revue", "…, tape ctrl+r") is read again, whatever the
/// first clause said. Each clause between colons and semicolons is read on its own.
fn others_left_out(s: &str) -> String {
    let mut out = String::new();
    let mut from = 0;
    for cut in s.match_indices([':', ';']).map(|(i, _)| i + 1).chain([s.len()]) {
        out.push_str(&others_in_clause(&s[from..cut]));
        from = cut;
    }
    out.trim_start().to_string()
}
fn others_in_clause(clause: &str) -> String {
    let lead = clause.len() - clause.trim_start().len();
    let c = &clause[lead..];
    let who = crate::re!(r"^(?:(?:et|puis|ensuite|alors|then|and)\s+)?(?:(?:l'|son |sa |leur |cet |cette |l'autre )agent|le coordinateur|(?:il|elle|ils|elles)(?:\s+(?:me|lui|leur|la|le|les|l'|se|s'|ne|n'))*|(?:the|its|their) agent|he|she|it|they|[a-z][a-z0-9]{1,5}-\d+)\b");
    if !who.is_match(c) || crate::re!(r"\btu\b|\btoi\b|\byou\b|^(?:il|elle) (?:te|t'|vous)").is_match(c) { return clause.to_string(); }
    // Its parts, cut at a comma or a linking word ("…, lance la CI", "… et relance la revue"): (start, end).
    let cuts: Vec<usize> = crate::re!(r",|\b(?:et|puis|ensuite|and|then)\b").find_iter(c).map(|m| m.start()).chain([c.len()]).collect();
    let (mut start, mut end) = (0, 0);
    for (i, &cut) in cuts.iter().enumerate() {
        let part = &c[start..cut];
        if key_named(part) || (i > 0 && board_order(part.trim_start_matches(','))) { break; }
        (start, end) = (cut, cut);
    }
    format!("{}{}", &clause[..lead], &c[end..])
}
/// A part of a sentence with a verb of the board in its first words, not on an agent's own work: an order to the human.
/// Any word may stand before the verb ("puis", "maintenant", "now", "du coup"), but no one who would be doing it ("il
/// relance la revue" is still said of someone else).
fn board_order(part: &str) -> bool {
    let Some(c) = crate::re!(r"^\s*((?:[\w'-]+\s+){0,3}?)(?:(?:relance|approuve|renvoie|r[ée]essaie|termine|fusionne|lance|tape|appuie|s[ée]lectionne|clique)z?|fais|faites|retry|approve|run|press|hit|type|merge|send|select|click|finish|review|fix)\b").captures(part) else { return false };
    if crate::re!(r"(?:^|\s)(?:il|elle|ils|elles|on|je|j'|nous|agent|l'agent|it|he|she|they|i|we|qui|who|[a-z][a-z0-9]{1,5}-\d+)(?:\s|$)|(?:^|\s)(?:j'|l'agent)").is_match(&c[1]) { return false; }
    !crate::re!(r"^\s*(?:(?:la|sa|ses|le|son|les|leur|its|the|their)\s+)?(?:ci|tests?|build|push|branche|branch|suite|contr[ôo]le|checks?|commit|rejeu|pipeline)\b|^\s*(?:pour la revue|for review)\b").is_match(&part[c.get(0).unwrap().end()..])
}
/// Says what the coordinator did, in the past: "j'ai lancé …", "je viens de relancer …", "c'est fait", "I ran …", or
/// what was done, in the passive: "DEMO-129 a été relancée", "board retry est lancé".
fn report(s: &str) -> bool {
    crate::re!(r"(?:^|[\s(,:;])(?:j'ai|je l'ai|je les ai|on a|nous avons|i(?:'ve| have)?|we(?:'ve| have))\s+(?:(?:bien|d[ée]j[àa]|aussi|donc|alors|maintenant|enfin|moi-m[êe]me|just|already|also|now)\s+)*(?:\w+(?:é|ée|és|ées)|fait|mis|transmis|soumis|remis|ran|launched|relaunched|approved|retried|sent|executed|started|did|typed|merged|restarted|finished|told|delegated|re-?ran|run|done)\b|\b(?:a|ont) (?:bien |d[ée]j[àa] )?[ée]t[ée] \w+(?:é|ée|és|ées)\b|\b(?:est|sont) (?:bien |d[ée]j[àa] )?(?:lanc|relanc|approuv|renvoy|fusionn|termin|ex[ée]cut)\w*[ée]e?s?\b|\b(?:has been|have been|was|were) (?:launched|relaunched|retried|approved|sent back|merged|run|finished|started)\b|(?:^|[\s(,:;])(?:je|on|nous|i|we)\s+(?:n'ai|n'avons|n'a|ne l'ai|ne les ai|haven't|have not|didn't|did not)\s+(?:pas|rien|jamais|encore|not|yet)?\b|\bje viens d(?:e |')|^(?:et |bon,? |voil[àa],? )?c'est (?:fait|lanc[ée]|relanc[ée]|approuv[ée]|fusionn[ée])\b|^done\b").is_match(s)
}
/// The sentence without what the human already gave, in a report of what was done: "après ta validation", "comme tu
/// l'as validé", "after your approval". A key or a gesture still to come ("après ton Ctrl+R", "quand tu auras") stays.
fn past_given_left_out(s: &str) -> String {
    let given = crate::re!(r"\b(?:apr[èe]s|suite [àa]|avec|selon|sur|after|with|per)\s+(?:ton|ta|tes|your)\s+(?:validation|accord|feu vert|ok|go|go-ahead|r[ée]ponse|confirmation|retour|choix|d[ée]cision|demande|approval|answer|yes|oui)\b");
    // Only up to the yes it names ("comme tu l'as validé"): what follows in the sentence is still read.
    let had = crate::re!(r"\b(?:comme|puisque|quand|d[èe]s que|since|as|after|once)\s+(?:tu|you)(?:'ve)?\s+(?:(?:me|te|nous|m'|t'|l'|les|le|la|it)\s*){0,2}(?:(?:as|avais|avez|aviez)\s+(?:bien |d[ée]j[àa] )?(?:\w+(?:é|ée|és|ées)|dit|dite|mis|écrit|écrite|choisie?)(?:\s+(?:ton|ta|tes)\s+(?:accord|feu vert|ok|go|validation|r[ée]ponse|confirmation|choix))?|(?:have |had )?(?:already )?(?:asked|said|approved|validated|agreed|confirmed|okayed|told me))\b");
    had.replace_all(&given.replace_all(s, ""), "").to_string()
}
/// A sentence that says the action is no longer needed, or that nothing is asked, asks for nothing in that clause.
fn no_longer(s: &str) -> bool { crate::re!(NO_LONGER).is_match(s) }
const NO_LONGER: &str = r"n'est plus|plus n[ée]cessaire|pas besoin|inutile|n'attend? rien|rien (?:n'est |à )?(?:demand|faire)|aucune action|no longer|not needed|no need|nothing (?:for you|to do|is asked)|does(?:n't| not) need";
/// The sentence without the clauses that say so, cut at a comma, a colon, a semicolon or a linking word: "DEMO-12 n'a
/// pas besoin de ta décision, mais approuve-la" still asks.
fn no_longer_left_out(s: &str) -> String {
    let parts: Vec<&str> = crate::re!(r"[,:;]|\b(?:mais|sauf|et|puis|ensuite|donc|sinon|alors|but|except|and|then|so|or else)\b").split(s).collect();
    parts.into_iter().filter(|p| !no_longer(p)).map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
}
/// The message in sentences, plain: lower case, without Markdown marks; and whether each one asks (ends in `?`).
fn sentences(message: &str) -> Vec<(String, bool)> {
    let text: String = message.to_lowercase().replace(['’', '‘'], "'").chars().filter(|c| !matches!(c, '*' | '`' | '_' | '#')).collect();
    let (mut out, mut one) = (vec![], String::new());
    let cs: Vec<char> = text.chars().collect();
    for (i, c) in cs.iter().enumerate() {
        let end = *c == '\n' || (matches!(c, '.' | '!' | '?') && cs.get(i + 1).is_none_or(|n| n.is_whitespace() || matches!(n, ')' | '"' | '»')));
        if !end { one.push(*c); continue; }
        let s = one.trim().trim_start_matches(|c: char| c == '-' || c == '•' || c == '>' || c.is_whitespace()).trim().to_string();
        // "1." of a numbered list is no sentence of its own.
        if !s.is_empty() && !s.chars().all(|c| c.is_ascii_digit()) { out.push((s, *c == '?')); }
        one.clear();
    }
    let s = one.trim().trim_start_matches(|c: char| c == '-' || c == '•' || c.is_whitespace()).to_string();
    if !s.is_empty() { out.push((s, false)); }
    out
}
/// What the coordinator is told when its message is held back: by its hook, with the sentence (the human never sees
/// that word back, held.rs); by the board in its chat, without it (`None`), as the chat shows the board's words.
pub fn words(sentence: Option<&str>) -> String {
    let which = sentence.map(|s| format!("this sentence does: \"{s}\"")).unwrap_or_else(|| "your last message did".into());
    format!("{HELD} Under approve.coordinator yes you never ask the human for an action of the board you can do yourself, and {which}. Do it yourself now (board retry <id> [\"<what to do differently>\"], board review <id>, board fix <id>, board approve <id> [--anyway], board finish <id>, board tell <id> <text>), choosing between them yourself, then write your message again saying what you did and why, in one line. Ask the human only for a real decision: something that cannot be undone or costs a lot (production, a message to someone outside, money, a business rule). If the board refuses the command, say so with its own words, without asking the human to do it instead, unless the refusal says to ask Jean: then give the way it names, with the command written so that root's terminal of the machine runs it too (sudo -u <the board's user> -i <the full path of herdr-projects> …, as the refusal writes it).")
}
/// The Stop hook's answer for this input: a block with the reason, or None to let the message through. `yes`: what
/// `approve.coordinator` says now.
pub fn decision(input: &Value, yes: bool) -> Option<Value> {
    if !yes { return None; }
    let said = if input.b("last_assistant_message") { input.t("last_assistant_message") } else { last_said(Path::new(input.s("transcript_path")))? };
    let sentence = held_back(&said)?;
    if input.b("transcript_path") && (let_through(Path::new(input.s("transcript_path"))) || super::jeans_own::answers(Path::new(input.s("transcript_path")), &said)) { return None; }
    Some(json!({ "decision": "block", "reason": words(Some(&sentence)) }))
}
/// The safety net: in the turn this conversation ends with, a message was held back and a board command ran after
/// that: what the coordinator says now passes, whatever its words (it did what it was told).
pub fn let_through(file: &Path) -> bool {
    let Ok(rows) = crate::agents::read_turn::tail_lines(file, crate::agents::read_turn::TAIL) else { return false };
    let (mut held, mut ran) = (false, false);
    for e in rows.iter().filter(|e| !e.b("isSidechain")) {
        let content = e.at("message").at("content");
        match e.s("type") {
            "user" if content.as_str().is_some_and(|t| t.trim_start().starts_with("Stop hook feedback:") && t.contains(HELD)) => held = true,
            // A new prompt starts a new turn: a tool's output or a note of the program's own does not.
            "user" if !e.b("isMeta") && (content.is_string() || content.as_array().is_some_and(|a| a.iter().any(|b| b.s("type") == "text"))) => (held, ran) = (false, false),
            "assistant" if held => ran |= content.as_array().is_some_and(|a| a.iter().any(|b| b.s("type") == "tool_use" && command(&b.at("input").s("command").to_lowercase()))),
            _ => {}
        }
    }
    held && ran
}
fn last_said(file: &Path) -> Option<String> { crate::agents::read_turn::read_claude(file, 1 << 20).map(|t| t.said).filter(|s| !s.is_empty()) }
/// One turn end: held back every time it asks, however often: the coordinator ends its turn by writing a message that
/// does not ask (what it did, or the board's refusal in the board's words).
pub fn turn_end(input: &Value, yes: bool) -> Option<Value> { decision(input, yes) }
/// The hook itself: Claude Code's Stop input on stdin, a block on stdout. Anything it cannot read lets the message through.
pub fn hook_main() -> i32 {
    use std::io::Read;
    let mut buf = String::new();
    let _ = std::io::stdin().take(4 << 20).read_to_string(&mut buf);
    let Ok(input) = serde_json::from_str::<Value>(&buf) else { return 0 };
    if let Some(d) = turn_end(&input, super::rules_yes::on()) { println!("{d}"); }
    0
}
/// The launch arguments of a Claude Code coordinator that hold this guard: a settings file in its own folder, added to
/// the human's own settings for that launch.
pub fn launch_args(kind: &str, dir: &Path) -> crate::err::Res<Vec<String>> {
    if kind != "claude" { return Ok(vec![]); }
    std::fs::create_dir_all(dir)?;
    let file = dir.join("guard.json");
    let command = format!("{} coordinator-guard", crate::util::shq(&crate::flow::send::shim().display().to_string()));
    std::fs::write(&file, json!({ "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": command, "timeout": 10 }] }] } }).to_string())?;
    Ok(vec!["--settings".into(), file.display().to_string()])
}
