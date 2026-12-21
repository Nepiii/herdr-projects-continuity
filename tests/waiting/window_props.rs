//! Only the shape of the window at the bottom of an agent's screen says whether it is a choice or a confirmation of the
//! agent (numbered options, its program's permission prompt), never the words of the conversation above it nor those
//! of a diff, a command or a file name. A login screen of the program itself, or a window of no known shape, is none.
use proptest::prelude::*;
use sw::flow::dialog::screen_is_choice;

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
/// Choices and confirmations of the agent, its program's ordinary permissions included.
const CHOICES: [&str; 8] = [
    "Comment lire les dates TRUMSY ?\n❯ 1. Dans un en-tête\n  2. Dans le corps\n  3. Type something.\nEnter to select · Esc to cancel",
    "Do you want to proceed?\n❯ 1. Yes\n  2. No, and tell Claude what to do differently (esc)",
    "☐ Format\nQuel format pour l'export ?\n❯ 1. CSV\n  2. PDF\nEnter to select · ↑/↓ to navigate · Esc to cancel",
    "Edit file\n gateway.ts\n  12 -  const body = req.body;\n  12 +  const token = req.headers['x-trumsy-token'];\nDo you want to make this edit to gateway.ts?\n❯ 1. Yes\n  2. Yes, allow all edits during this session (shift+tab)\n  3. No, and tell Claude what to do differently (esc)",
    "Bash command\n  gh secret set CF_API_TOKEN --repo me/app\nDo you want to proceed?\n❯ 1. Yes\n  2. No, and tell Claude what to do differently (esc)",
    "Read file\n  Read(docs/access.md)\nDo you want to proceed?\n❯ 1. Yes\n  2. No (esc)",
    "Il me faut le jeton de l'API TRUMSY : lequel ?\n❯ 1. Celui de prod\n  2. Celui de test",
    "Would you like to run the following command?\n  $ curl -H \"Authorization: Bearer $TOKEN\" https://api.example.com/login\n› 1. Yes, proceed\n  2. No, and tell Codex what to do differently (esc)",
];
/// The program's own login screens, and windows of no known shape: in doubt, none is a choice.
const NOT: [&str; 5] = [
    "Select login method:\n❯ 1. Claude account with subscription\n  2. Anthropic Console account",
    "Sign in with ChatGPT\n› 1. Sign in with ChatGPT\n  2. Provide your own API key",
    "Browser didn't open? Use the url below to sign in:\nhttps://claude.ai/oauth/authorize?code=true\nPaste code here if prompted >",
    "Enter your API key:",
    "Press Enter to continue…",
];

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() })]
    #[test]
    fn only_the_shape_of_the_window_says_it_is_a_choice(said in prop::collection::vec(0..SAID.len(), 0..6), rule in any::<bool>(), choice in any::<bool>(), pick in 0usize..40) {
        let window = if choice { CHOICES[pick % CHOICES.len()] } else { NOT[pick % NOT.len()] };
        let mut lines: Vec<String> = said.iter().map(|i| SAID[*i].to_string()).collect();
        lines.push(if rule { "─".repeat(60) } else { String::new() });
        lines.push(window.to_string());
        let screen = lines.join("\n");
        prop_assert_eq!(screen_is_choice(&screen), choice, "{}", screen);
    }
}
