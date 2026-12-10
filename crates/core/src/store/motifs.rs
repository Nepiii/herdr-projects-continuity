//! The families of blocked-report motifs, including the names already recorded by older boards.

pub const FAMILIES: [&str; 5] = ["regle-metier", "acces", "message-tiers", "outil-en-panne", "attente-resultat"];
pub const REVERSIBLE: [&str; 2] = ["choix-code-local", "test-local"];
pub const ALIASES: [(&str, &str); 5] = [
    ("client", "message-tiers"),
    ("irreversible", "regle-metier"),
    ("meta-analyse", "regle-metier"),
    ("limite-revue", "regle-metier"),
    ("limite-budget", "regle-metier"),
];

pub fn family(motif: &str) -> Option<&str> {
    FAMILIES.into_iter().find(|name| *name == motif)
        .or_else(|| ALIASES.into_iter().find_map(|(name, family)| (name == motif).then_some(family)))
        .or_else(|| REVERSIBLE.contains(&motif).then_some("regle-metier"))
}
