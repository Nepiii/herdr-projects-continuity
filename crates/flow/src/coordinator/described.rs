//! What a coordinator's sentence only describes of the human's part, a rule or a fix, left out before the guard on its
//! last message (ask_guard.rs) reads it. A closed list of forms, each removed whole and only as written here: "qui
//! n'appartient qu'à toi", "réservée à toi", "quand c'est vraiment à toi", "tu approuves depuis la notification",
//! "la façon dont tu approuves", "il attend ton accord pour approuver toute relecture". Every other form is read as it
//! was, so a request still asks ("tu approuves maintenant DEMO-24", "car elle attend ton accord", "il ne reste qu'à toi
//! de relancer"); and a form that names a task ("tu approuves DEMO-24 depuis le board") is no description.

/// The verbs of the board said to the human in the present.
const PRESENT: &str = r"(?:approuves|relances|renvoies|fusionnes|termines|lances|r[ée]essaies)";

/// The sentence (lower case) without the forms that only describe.
pub fn left_out(s: &str) -> String {
    // What is the human's alone: "qui n'appartient qu'à toi", "réservée à toi". Not "qu'à toi de relancer".
    let s = crate::re!(r"\b(?:n'appartien(?:t|nent)|ne revien(?:t|nent)) qu'[àa] toi\b(\s*d(?:e\b|'))?|\br[ée]serv[ée]e?s?\s+[àa] toi\b")
        .replace_all(s, |c: &regex::Captures| if c.get(1).is_some() { c[0].to_string() } else { String::new() });
    // The rule of when it is theirs: "quand c'est vraiment à toi". What the sentence says after it is still read.
    let s = crate::re!(r"\b(?:quand|lorsque|si) (?:c'est|ce sera) (?:vraiment |bien )?[àa] toi\b").replace_all(&s, "");
    // How they act from now on, with no task to act on: "tu approuves depuis la notification", "la façon dont tu approuves".
    let how = format!(r"\btu {PRESENT} (?:(?:depuis|par|via|avec|en)\b|hors d(?:u|es?)\b|hors d')[^,;:]*|\b(?:fa[çc]on|mani[èe]re) dont tu {PRESENT}\b[^,;:]*");
    let s = regex::Regex::new(&how).map(|r| r.replace_all(&s, |c: &regex::Captures| if names_task(&c[0]) { c[0].to_string() } else { String::new() }).to_string()).unwrap_or(s.to_string());
    // A rule over every review, not a task waiting: "il attend ton accord pour approuver toute relecture négative".
    crate::re!(r"\battend(?:s|ent)? ton accord pour \w+ (?:toute|tout|toutes|tous|chaque)\b").replace_all(&s, "").to_string()
}
/// Does this part name a task or its review: an id, "la revue", "sa revue".
fn names_task(part: &str) -> bool { crate::re!(r"\b[a-z][a-z0-9]{1,5}-\d+\b|\b(?:la|sa|cette|ta|leur) revue\b").is_match(part) }
