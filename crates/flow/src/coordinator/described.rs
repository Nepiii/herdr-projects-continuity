//! The one form of a coordinator's sentence that describes a rule or a fix of the board and asks nothing, read before
//! the guard on its last message (ask_guard.rs): the action named only as "la façon d'approuver" (no task after it), with
//! "qui n'appartient qu'à toi" or "quand c'est vraiment à toi" beside it. Those two say whose that action is, not a
//! request: they are left out of such a sentence only. Any other verb of the board, a key or a command in the sentence
//! ("tu approuves depuis le board", "approuve-la", "board approve"), and it is read whole, as before.

/// The sentence (lower case) without "qu'à toi" and "quand c'est à toi", when it is in the one form; else as it is.
pub fn left_out(s: &str) -> String {
    let named = crate::re!(r"\bla (?:fa[çc]on|mani[èe]re) d'(?:approuver|relancer|renvoyer|fusionner|terminer|r[ée]essayer)\b(\s+[a-z][a-z0-9]{1,5}-\d+\b)?");
    if !named.is_match(s) || named.captures_iter(s).any(|c| c.get(1).is_some()) { return s.to_string(); }
    let rest = named.replace_all(s, "");
    if super::ask_guard::board_word(&rest) || crate::re!(r"\bctrl|\bcontrol\b|\bctl\b|\^|herdr-projects|\bboard\s+(?:--?[\w.-]+\s+)*(?:retry|review|fix|approve|finish|tell|delegate)\b").is_match(&rest) { return s.to_string(); }
    crate::re!(r"\b(?:n'appartien(?:t|nent)|ne revien(?:t|nent)) qu'[àa] toi\b|\b(?:quand|lorsque|si) c'est (?:vraiment |bien )?[àa] toi\b").replace_all(s, "").to_string()
}
