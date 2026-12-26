//! Who a verb of the board speaks to, and what it aims at, read before the guard on a coordinator's last message judges
//! a sentence (ask_guard.rs). "Relance", "renvoie", "termine", "lance"… are an order, a present and sometimes a noun, and
//! are said of a script or a customer as often as of a task: the word alone asks nothing. It counts only when it is said
//! to the human (not of someone else, "Alice […] renvoie Bob vers Chloé"; not named or quoted, "une relance", "comme
//! « approuve-la »") and when what it acts on is the board's: a task, its review, a key or a command in its sentence or,
//! for a thing or a pronoun, in the sentence it refers to. A verb with no object of its own takes it from its sentence or
//! the one right before (object.rs); a short order alone ("Relance-la.", "Approuve.") is read with the whole message. A
//! verb that fails is taken out; the rest is read as before.
use super::object::{gives, merged, page, page_named, unsaid};
use std::collections::HashSet;

/// The verbs judged here. `WEAK`: those that may be the board's own (ask_guard.rs `board_word`); the others only make a gesture.
const VERBS: &str = r"\b(?:relanc(?:e|er|es|ez|erai|era)|r[ée]essa(?:ie|ies|yer|yez|ierai)|renvoi(?:e|es|s)|renvoy(?:er|ez)|approuv(?:e|er|es|ez|erai|era)|fusionn(?:e|er|es|ez|erai|era)|termin(?:e|er|es|ez)|retry|approve|re-?run|lance|tape|appuie|s[ée]lectionne|clique)\b";
const WEAK: &str = r"^(?:relanc|r[ée]essa|renvo|approuv|fusionn|termin|retry|approve|re-?run)";
/// The forms that are both an order and the present of someone else ("relance", never "relances" or "relancer").
const BOTH: &str = r"^(?:relance|r[ée]essaie|renvoie|approuve|fusionne|termine|lance|tape|appuie|s[ée]lectionne|clique)$";
/// Words after "le", "la", "ce"… that are no one and nothing a verb could be said of: a time, a turn of phrase.
const NO_THING: &str = r"^(?:fois|soir|soir[ée]e|matin|matin[ée]e|jour|journ[ée]e|nuit|semaine|heure|moment|instant|apr[èe]s-midi|coup|suite|reste|mieux|fa[çc]on|cas|cause|m[êe]me|plus|moins)$";
const NOUN: &str = r"(?:l'|(?:le|la|les|un|une|ce|cet|cette|ces|son|sa|ses|leur|leurs|mon|ma|mes)\s+)([\w-]+)";

/// What is started again as a task is, and is none: the one kind of thing a pronoun stands for rather than the task.
const RUN: &str = r"^(?:scripts?|programmes?|commandes?|sauvegardes?|services?|serveurs?|installeurs?|minuteurs?|jobs?|apps?|applis?|applications?|workflows?|conteneurs?|synchronisations?|imports?|exports?)$";
/// Those "la" may stand for; "le" stands for the others.
const RUN_LA: &str = r"^(?:commandes?|sauvegardes?|apps?|applis?|applications?|synchronisations?)$";
/// What stands before a thing a verb acts on.
const DET: &str = r"(?:(?:tout|toute|tous|toutes)\s+)?(?:l'|(?:le|la|les|un|une|des|ce|cet|cette|ces|son|sa|ses|leurs?|ton|ta|tes|mon|ma|mes|notre|nos|votre|vos|chaque|the|an?|its|your|their)\s+)";
/// The name of a file that is run, its folder too.
const FILE: &str = r"[\w./~-]*\w\.(?:sh|bash|zsh|py|mjs|cjs|js|ts|rb|pl|ps1|bat|sql)\b";

/// A message as this file reads it: its sentences in lower case without what they only quote, and the names of people
/// (or of firms, products) in it.
pub struct Message { said: Vec<String>, names: HashSet<String> }
/// One verb where it stands: what is before it in its sentence, itself, what is after.
struct Verb<'a> { before: &'a str, word: &'a str, after: &'a str }
/// What a verb acts on. `Other`: never the board's (a person, a script). `Thing`: what its sentence does not tell.
enum Object { Other, Thing, It(&'static str), Unsaid }

impl Message {
    /// `sentences`: the message's, with its capitals (they tell a name).
    pub fn read(sentences: &[String]) -> Message {
        let mut open = false;
        let closes = |i: usize| sentences.iter().skip(i + 1).take(3).find_map(|s| s.find(['«', '»']).map(|k| s[k..].starts_with('»'))).unwrap_or(false);
        let said = sentences.iter().enumerate().map(|(i, s)| uncited(&s.to_lowercase(), &mut open, closes(i))).collect();
        Message { said, names: sentences.iter().flat_map(|s| names(s)).collect() }
    }
    /// Sentence `i` without the verbs of the board that ask nothing of the human there. `question`: it ends in `?`.
    pub fn aimed(&self, i: usize, question: bool) -> String {
        let s = &self.said[i];
        let (mut out, mut from) = (String::with_capacity(s.len()), 0);
        for m in crate::re!(VERBS).find_iter(s) {
            let v = Verb { before: &s[..m.start()], word: m.as_str(), after: &s[m.end()..] };
            if !(named(&v) || (!question && noun(&v)) || self.someone_else(&v) || !self.aims(i, &v)) { continue; }
            out.push_str(&s[from..m.start()]);
            from = m.end();
        }
        out.push_str(&s[from..]);
        out
    }
    /// Does the verb act on the board: on what its sentence names, or on what it points at.
    fn aims(&self, i: usize, v: &Verb) -> bool {
        if !crate::re!(WEAK).is_match(v.word) { return true; }
        let object = self.object(v);
        if matches!(object, Object::Other) {
            // "Relance le script. Puis DEMO-12.": the next words go on with the same order.
            return self.said.get(i + 1).is_some_and(|s| s.split_whitespace().count() < 6 && crate::re!(r"^(?:et|puis|ensuite|and|then)\s").is_match(s) && joined(s));
        }
        let last = i.checked_sub(1).map(|k| self.said[k].as_str());
        if let Object::It(det) = object && !crate::re!(r"^(?:approuv|fusionn)").is_match(v.word) && !of_board(v.after) {
            if self.said[i].split_whitespace().count() > 3 { return self.points_at_board(i, v, det); }
            // "Le formulaire était vide. Renvoie-le.": a short order, right after the page or the form it is said of.
            if last.is_some_and(|s| page_named(s, det) && !gives(s)) { return false; }
        }
        if matches!(object, Object::Unsaid) && !v.word.starts_with("approuv") && v.word != "approve" { return unsaid(v.before, v.after, last); }
        if of_board(&self.said[i]) || v.word.starts_with("fusionn") { return true; }
        // "Relance-la.", "Tu la relances ?", "Relance.": nothing in it says what, the whole message does.
        !matches!(object, Object::Thing) || (i > 0 && of_board(&self.said[i - 1]))
    }
    /// What "le", "la", "les" stand for, read back clause by clause: the board's, unless something that is run stands
    /// nearer ("J'ai relu ce script. […] Tu peux le relancer"). Any other thing ("la panne est passée, tu peux la
    /// relancer") takes the task's place only when nothing of the board is named before it.
    fn points_at_board(&self, i: usize, v: &Verb, det: &str) -> bool {
        let mut other = false;
        for text in std::iter::once(v.before).chain(self.said[..i].iter().rev().map(String::as_str)) {
            for clause in text.rsplit([',', ';', ':']) {
                if gives(clause) { return true; }
                if run_named(clause, det) || page_named(clause, det) { return false; }
                other |= things(clause, det).next().is_some();
            }
        }
        !other
    }
    fn object(&self, v: &Verb) -> Object {
        if let Some(c) = crate::re!(r"^-(le|la|les)\b").captures(v.after) { return it(&c[1]); }
        // Words that say when or how, before the object: "relance encore une fois les contrôles".
        let after = crate::re!(r"^\s*(?:(?:encore|aussi|donc|d'abord|ensuite|maintenant|vite|simplement|juste|directement|toi-m[êe]me|aujourd'hui|une (?:derni[èe]re |nouvelle |seconde )?fois|now|again)\s+)*").replace(v.after, "");
        if let Some(w) = crate::re!(r"^(?:m\.|mme|monsieur|madame)?\s*([\w-]+)").captures(&after) {
            if self.names.contains(&w[1]) && !crate::re!(r"^(?:approuv|fusionn)").is_match(v.word) && !joined(&after) { return Object::Other; }
        }
        // A script said by its name, or as one: "relancer agrandir.sh", "relancer le script".
        // Not when the task is named with it ("relance l'export DEMO-12"), nor to approve it: that is the task's.
        let files = crate::re!(FILE).replace_all(&after, " ");
        let own = crate::re!(r"^(?:approuv|fusionn)").is_match(v.word) || of_board(&files);
        if !own && (crate::re!(&format!(r"^(?:[«\x22]\s*)?(?:(?:bash|sh|zsh|python3?|node)\s+)?{FILE}")).is_match(&after) || crate::re!(&format!(r"^{DET}([\w-]+)(?:\s+([\w-]+))?")).captures(&after).is_some_and(|c| [1, 2].iter().any(|n| c.get(*n).is_some_and(|w| w.as_str() != "commande" && crate::re!(RUN).is_match(w.as_str()))))) { return Object::Other; }
        // "Renvoie le formulaire", "fusionne les deux fichiers"; not "renvoie la page en revue", nor "fusionne la page".
        if !of_board(&after) && !v.word.starts_with("approuv") && v.word != "approve" && crate::re!(&format!(r"^{DET}([\w-]+)(?:\s+([\w-]+))?")).captures(&after).is_some_and(|c| [1, 2].iter().any(|n| c.get(*n).is_some_and(|w| if v.word.starts_with("fusionn") { merged(w.as_str()) } else { page(w.as_str()) }))) { return Object::Other; }
        // "Réessaie un peu plus tard", "relance une heure après": when, not what.
        if crate::re!(&format!(r"^{DET}([\w-]+)")).captures(&after).is_some_and(|c| !crate::re!(r"^(?:peu|instant|minutes?|heures?)$").is_match(&c[1])) { return Object::Thing; }
        crate::re!(r"\b(le|la|les)\s+$").captures(v.before).map_or(Object::Unsaid, |c| it(&c[1]))
    }
    /// Is the verb said of someone else: its subject stands right before it ("le board réessaie", "Alice te renvoie"), or
    /// it shares the subject of what comes before "et", "puis" ("Alice lit le mail et renvoie Bob").
    fn someone_else(&self, v: &Verb) -> bool {
        if v.after.starts_with('-') || !crate::re!(BOTH).is_match(v.word) { return false; }
        let part = v.before.rsplit([',', ';', ':', '(']).next().unwrap_or("");
        let bare = crate::re!(r"(?:\b(?:ne|me|te|se|le|la|les|lui|leur|nous|vous|en|y)\s+|\b[nmtsl]')+$").replace(part, "");
        if crate::re!(r"\b(?:je|tu|on|fais|faites|faire|lance[rsz]?)\s*$|\bj'\s*$").is_match(&bare) { return false; }
        // An order never has "la", "te", "ne" before it: it is someone's present, unless it is the coordinator's own.
        if bare.len() < part.len() { return !crate::re!(r"\b(?:je|on)\b|\bj'").is_match(&bare); }
        if crate::re!(r"\b(?:il|elle|ils|elles|qui)\s+$").is_match(part) || part.split_whitespace().last().is_some_and(|w| self.names.contains(w)) { return true; }
        let subject = crate::re!(&format!(r"(?:^\s*|(\w+)\s+){NOUN}(?:\s+(?:d'|(?:de|du|des)\s+)[\w-]+|\s+[a-z][a-z0-9]{{1,5}}-[\d-]+)?\s+$"));
        if let Some(c) = subject.captures(part) {
            let place = c.get(1).is_some_and(|w| crate::re!(r"^(?:sur|dans|depuis|avec|pour|apr[èe]s|avant|à|par|de|en|chez|sous|d[èe]s|vers)$").is_match(w.as_str()));
            if !place && !crate::re!(NO_THING).is_match(&c[2]) { return true; }
        }
        let clause = v.before.rsplit([';', ':']).next().unwrap_or("");
        crate::re!(r"(?:^|[\s,])(?:et|puis)(?:\s+(?:puis|ensuite))?\s+$").find(clause).is_some_and(|m| self.shared(&clause[..m.start()]))
    }
    /// Is the last subject of this text someone who acts now: a person, or an agent or a thing with a verb of action
    /// ("l'agent note ta décision"), not one that only is or waits ("DEMO-12 est prête, puis approuve" asks the human).
    fn shared(&self, text: &str) -> bool {
        for part in text.rsplit(',') {
            let lead = crate::re!(r"^\s*(?:(?:et|puis|mais|donc|alors|sinon|ensuite|enfin|d[ée]sormais)\s+)?").find(part).map_or(0, |m| m.end());
            if part[lead..].split_whitespace().next().is_some_and(|w| self.names.contains(w)) { return true; }
            let said = crate::re!(&format!(r"\b(je|tu|on|you)\b|\b(j)'|\b(?:il|elle|ils|elles)\b|(?:\b(?:que|où|dont|si|quand|lorsque)\s+|\bqu'){NOUN}"));
            let head = crate::re!(&format!(r"^{NOUN}")).captures(&part[lead..]).map(|c| (lead + c.get(0).unwrap().end(), c[1].to_string()));
            let last = said.captures_iter(part).last().map(|c| (c.get(0).unwrap().end(), c.get(1).or(c.get(2)).is_some(), c.get(3).map(|n| n.as_str().to_string())));
            let (end, who) = match (last, head) {
                (Some((_, true, _)), _) => return false,
                (Some((end, _, who)), _) => (end, who),
                (None, Some((end, who))) => (end, Some(who)),
                // Another of its acts, or how it does them (", relance ses tests", ", avec un contrôle"): its subject is before.
                (None, None) if part.trim().is_empty() || crate::re!(r"^\s*(?:\w+[estd]|avec|dans|par|pour|sur|en)\s").is_match(part) => continue,
                (None, None) => return false,
            };
            if who.is_some_and(|w| crate::re!(r"^(?:t[âa]ches?|revues?|reviews?|pr|cartes?|branches?|ci)$").is_match(&w) || crate::re!(NO_THING).is_match(&w)) { return false; }
            // "Il a résolu le conflit et relance les contrôles": what they did, then what they do now.
            if crate::re!(r"^(?:\s+(?:d'|(?:de|du|des)\s+)[\w-]+)?\s+(?:l'|les\s+|la\s+|le\s+)?(?:a|ont)\s+(?:(?:bien|aussi|d[ée]j[àa]|enfin|tout)\s+)?\w+(?:é|ée|és|ées|i|is|it|ert|u|us)\b").is_match(&part[end..]) { return true; }
            return !crate::re!(r"^(?:\s+(?:d'|(?:de|du|des)\s+)[\w-]+)?\s*(?:(?:ne|se|me|te|y|en)\s+|[nsmtl]')*(?:est|sont|[ée]tai(?:t|ent)|a|ont|avai(?:t|ent)|attend(?:ent)?|restent?|faut|faudrai?t?|suffit|manque)\b").is_match(&part[end..]);
        }
        false
    }
}
/// Is a task asked for along with what comes first: "relance Alice, puis DEMO-12"?
fn joined(after: &str) -> bool {
    crate::re!(r"\b(?:et|puis|ensuite|and|then)\s+(?:(?:puis|ensuite|aussi|then|also)\s+)*").find_iter(after).any(|m| !after[m.end()..].starts_with("merge") && of_board(&after[m.end()..].split_whitespace().take(2).collect::<Vec<_>>().join(" ")))
}
fn it(det: &str) -> Object { Object::It(match det { "le" => "le", "la" => "la", _ => "les" }) }
/// Does the sentence name something of the board: a task, its review, its agent, a key, a command?
pub(super) fn of_board(s: &str) -> bool {
    super::business_use::target(s) || super::ask_guard::firm(s) || crate::re!(r"\breview\b|\b(?:tours?|rounds?|tentatives?|approbations?)\b").is_match(s)
}
/// The things a text names that "le", "la" or "les" may stand for.
pub(super) fn things<'a>(s: &'a str, det: &str) -> impl Iterator<Item = &'a str> {
    let r = match det {
        "le" => crate::re!(r"(?:^|(\w+)\s+|\W)(?:(?:le|un|ce|cet|son|mon|ton|notre|votre|leur|du|au)\s+|l')([\w-]+)"),
        "la" => crate::re!(r"(?:^|(\w+)\s+|\W)(?:(?:la|une|cette|sa|ma|ta|notre|votre|leur)\s+|l')([\w-]+)"),
        _ => crate::re!(r"(?:^|(\w+)\s+|\W)(?:les|des|ces|ses|mes|tes|nos|vos|leurs|deux|trois)\s+([\w-]+)"),
    };
    // "Je le refais", "tu peux la voir": a pronoun, not a thing.
    r.captures_iter(s).filter(|c| !c.get(1).is_some_and(|w| crate::re!(r"^(?:je|tu|il|elle|on|ils|elles|ne|qui|peu[xt]|doi[st]|vai?s?|veu[xt]|pas)$").is_match(w.as_str())))
        .filter_map(|c| c.get(2).map(|w| w.as_str())).filter(|w| !crate::re!(NO_THING).is_match(w))
}
/// Does the text name something that is run, which "le", "la" or "les" may stand for? A file's name is a "le".
pub(super) fn run_named(s: &str, det: &str) -> bool {
    let files = crate::re!(&format!(r"(?:^|[\s(«]){FILE}")).find_iter(s).count();
    things(s, det).any(|w| crate::re!(RUN).is_match(w) && (det == "les" || crate::re!(RUN_LA).is_match(w) == (det == "la"))) || (det == "le" && files > 0) || (det == "les" && files > 1)
}
/// A verb of the board named as a word: a command that is refused or answers ("approve est refusé", "retry : « … »"),
/// the means of what was done ("…, avec board retry"), what a text speaks of ("la ligne parle de relancer").
fn named(v: &Verb) -> bool {
    if crate::re!(r"\b(?:parl\w+|mentionn\w+)\s+(?:\w+\s+)?de\s+$").is_match(v.before) { return true; }
    crate::re!(r"^(?:retry|approve)$").is_match(v.word)
        && (crate::re!(r"^(?:\s+--?[\w-]+)*(?:\s+(?:est|[ée]tait|a|avait|r[ée]pond\w*|reste|is|was|has)\b|\s*:\s*(?:«|[;,]|$))").is_match(v.after)
            || crate::re!(r"(?:[,(]|(?:é|ée|és|ées))\s*(?:avec|par|via|with|by)\s+(?:board\s+|herdr-projects\s+)?$").is_match(v.before))
}
/// The verb is a noun ("une relance échouerait", "un approve lancé hier") that no one is asked to give or start.
fn noun(v: &Verb) -> bool {
    if !crate::re!(r"^(?:relance|retry|approve)$").is_match(v.word) { return false; }
    let cut = |c: char| matches!(c, ',' | ';' | ':');
    let (before, after) = (v.before.rsplit(cut).next().unwrap_or(""), v.after.split(cut).next().unwrap_or(""));
    // The title of a point: "Relance automatique d'un contrôle", "Relance : j'ai …".
    if before.trim().is_empty() && v.word == "relance" { return crate::re!(r"^\s*:\s*j(?:e\b|')").is_match(v.after) || (!of_board(after) && crate::re!(r"^\s+[a-zà-ÿ]+\s+(?:d'|(?:de|du|des)\s)").is_match(after)); }
    crate::re!(r"(?:^|[\s'])(?:une?|la|le|les|cette|ce|sans|de|aucune?|chaque|par|avant|apr[èe]s|nouvelle|nouveau|autre|premi[èe]re?|derni[èe]re?|seconde?)\s+$").is_match(before)
        && !crate::re!(r"\b(?:je|tu|il|elle|on|qui|ne)\s+(?:la|le|les)\s+$").is_match(before)
        && !crate::re!(r"\bt(?:a|on)\s+(?:\w+\s+)?$|\b(?:tu|toi|you|fais|faites|faire|lance[rsz]?|run|start|please|needs?|attend\w*|demande\w*)\b|\bfau(?:t|dra(?:it)?)\s+(?:une?|la|cette)\b").is_match(before)
        && !crate::re!(r"\bde ta part\b|\b[àa] toi\b").is_match(after)
}
/// The sentence (lower case) without what it quotes: words cited ask nothing where they stand. A command, a key or any
/// words quoted for the human to type stay, and so do a quote with no verb of the board in it and a sentence that is all quote. `open`: a quote of an earlier sentence is still
/// open; `closes`: one left open here is closed further on.
fn uncited(s: &str, open: &mut bool, closes: bool) -> String {
    let mut s = s.to_string();
    if *open {
        let Some(k) = s.find('»') else { return String::new() };
        s = s[k + '»'.len_utf8()..].to_string();
    }
    let left = s.rfind('«').filter(|k| !s[*k..].contains('»'));
    *open = left.is_some() && closes;
    let out = crate::re!(r#"«[^»]*(?:»|$)|"[^"]*"|“[^”]*”"#).replace_all(&s, |c: &regex::Captures| if super::ask_guard::firm(&c[0]) || crate::re!(r"\btape[rsz]?\b[^«».;]*$").is_match(&s[..c.get(0).unwrap().start()]) || !crate::re!(VERBS).is_match(&c[0]) { c[0].to_string() } else { " ".into() }).to_string();
    if out.chars().any(char::is_alphanumeric) { out } else { s }
}
/// The names in a sentence (lower case): a word with a capital inside it, or at the start of a clause when what follows
/// says it is someone ("Alice ne te pose pas …"). The human, the board and the agents' programs are no such name.
fn names(s: &str) -> Vec<String> {
    crate::re!(r"\b\p{Lu}\p{Ll}+(?:-\p{Lu}\p{Ll}+)*\b").find_iter(s).filter(|m| {
        let (before, after) = (s[..m.start()].trim_end(), &s[m.end()..]);
        let starts = !before.chars().any(char::is_alphanumeric) || before.ends_with([':', ';', '(', '«', '"', '“', '.', '!', '?', '—', '–']);
        !crate::re!(r"^-?\d|^-\w").is_match(after) && (!starts || crate::re!(r"^\s+(?:(?:ne|te|me|se|lui|leur|nous|vous|a|est|va)\s|[ntms]')").is_match(after))
    }).map(|m| m.as_str().to_lowercase()).filter(|w| !crate::re!(VERBS).is_match(w)
        && !crate::re!(r"^(?:jean|board|ctrl|control|claude|codex|code|agent|bash|je|tu|il|elle|on|ils|elles|ce|cela|[çc]a|tout|toute|tous|toutes|rien|aucune?|personne|qui|le|la|les|un|une|son|sa|ses|cette|et|mais|puis|revue|review|t[âa]che|task|pr|ci|build|check|fusion|branche)$").is_match(w)).collect()
}
