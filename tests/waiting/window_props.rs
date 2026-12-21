//! Whatever the conversation above an agent's window says, only the window itself tells a request for a secret or an
//! access (a token, a jeton, a password, a login) from an ordinary choice: words of the conversation never make a choice
//! a login, nor do those of an ordinary permission's own diff, command or file names, and a secret asked for in the
//! window is always seen.
use proptest::prelude::*;
use sw::flow::dialog::screen_asks_access;

const SAID: [&str; 10] = [
    "⏺ Refining migration spec and Access requirements",
    "⏺ Le jeton Cloudflare devient un secret GitHub.",
    "⏺ L'app lit TRUMSY avec un token\n  stocké en secret, sans connexion manuelle.",
    "● Checked the login flow and the API key rotation.",
    "  ⎿  Read docs/access.md (40 lines)",
    "⏺ Bash(gh auth status)\n  ⎿  Logged in to github.com with a token",
    "• Codex: the password reset page needs no change.",
    "> Peux-tu vérifier l'accès au Drive ?",
    "⏺ Plain words, nothing secret-looking here.",
    "✻ Mustering… (3m · ↓ 2k tokens)",
];
const CHOICES: [&str; 3] = [
    "Comment lire les dates TRUMSY ?\n❯ 1. Dans un en-tête\n  2. Dans le corps\n  3. Type something.\nEnter to select · Esc to cancel",
    "Do you want to proceed?\n❯ 1. Yes\n  2. No, and tell Claude what to do differently (esc)",
    "☐ Format\nQuel format pour l'export ?\n❯ 1. CSV\n  2. PDF\nEnter to select · ↑/↓ to navigate · Esc to cancel",
];
/// Ordinary permissions of the agent's program: whatever their own diff, command or file names, they ask no secret.
const PERMISSIONS: [&str; 5] = [
    "Edit file\n gateway.ts\n  12 -  const body = req.body;\n  12 +  const token = req.headers['x-trumsy-token'];\nDo you want to make this edit to gateway.ts?\n❯ 1. Yes\n  2. Yes, allow all edits during this session (shift+tab)\n  3. No, and tell Claude what to do differently (esc)",
    "Bash command\n  gh secret set CF_API_TOKEN --repo me/app\n  Store the Cloudflare token as a GitHub secret\nDo you want to proceed?\n❯ 1. Yes\n  2. No, and tell Claude what to do differently (esc)",
    "Read file\n  Read(docs/access.md)\nDo you want to proceed?\n❯ 1. Yes\n  2. Yes, and don't ask again for reads in docs/\n  3. No (esc)",
    "Create file\n secrets/README.md\nDo you want to create README.md?\n❯ 1. Yes\n  2. No (esc)",
    "Would you like to run the following command?\n  $ curl -H \"Authorization: Bearer $TOKEN\" https://api.example.com/login\n› 1. Yes, proceed\n  2. No, and tell Codex what to do differently (esc)",
];
const SECRETS: [&str; 5] = [
    "Il me faut le jeton de l'API TRUMSY pour continuer.\n❯ 1. Coller le jeton\n  2. Type something.\nEsc to cancel",
    "Il me faut le token de l'API TRUMSY pour continuer.\n❯ 1. Coller le token\n  2. Type something.\nEsc to cancel",
    "Quel mot de passe pour le compte TRUMSY ?\n❯ 1. Je le colle\n  2. Type something.\nEsc to cancel",
    "Select login method:\n❯ 1. Claude account with subscription\n  2. Anthropic Console account",
    "Donne-moi l'accès au dossier Drive du client ?\n❯ 1. Accès donné\n  2. Type something.\nEsc to cancel",
];

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() })]
    #[test]
    fn only_the_window_itself_says_whether_it_asks_for_a_secret(said in prop::collection::vec(0..SAID.len(), 0..6), rule in any::<bool>(), secret in any::<bool>(), pick in 0usize..40) {
        let ordinary: Vec<&str> = CHOICES.iter().chain(PERMISSIONS.iter()).copied().collect();
        let window = if secret { SECRETS[pick % SECRETS.len()] } else { ordinary[pick % ordinary.len()] };
        let mut lines: Vec<String> = said.iter().map(|i| SAID[*i].to_string()).collect();
        if rule { lines.push("─".repeat(60)); } else { lines.push(String::new()); }
        lines.push(window.to_string());
        let screen = lines.join("\n");
        prop_assert_eq!(screen_asks_access(&screen), secret, "{}", screen);
    }
}
