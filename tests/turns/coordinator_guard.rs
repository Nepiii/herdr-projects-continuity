//! Under `approve.coordinator yes` a coordinator acts instead of asking the human for an action of the board: its rules
//! say so (coordinator/rules_yes.rs), and the guard on its last message (coordinator/ask_guard.rs) holds back one that
//! asks anyway, on messages shaped as real ones of a project's coordinator (DEMO-129 among them); a real decision passes.
use crate::common;
use common::*;
use common::pilot::cli;
use serde_json::{json, Value};
use sw::coordinator::ask_guard::{asks_board_action, decision, launch_args, turn_end};
use sw::coordinator::rules::rules;
use sw::json::*;

/// DEMO-129: a message that asked the human for a key of the board instead of running `retry`.
pub(super) const DEMO_129: &str = "La mise à jour du lecteur de flux (DEMO-129) est bloquée à sa limite de revues, sur un défaut majeur. Il faut un Ctrl+R de ta part.

**Le défaut :** si deux articles arrivent dans la même seconde, le lecteur peut n'en afficher qu'un. L'ordre d'arrivée décide, et le test ne le fixe pas.

**Ce que je dirai à l'agent après ton Ctrl+R :** trier les articles par identifiant avant de les comparer, et ajouter un test où les deux arrivent ensemble.

DEMO-87 continue de son côté : ses tests passent, il pousse bientôt.

**Tu fais Ctrl+R sur DEMO-129 ?** Je recommande oui.";
/// DEMO-129 again, once it had started again: it asks nothing.
const DEMO_129_LATER: &str = "Bien vu, DEMO-129 a déjà repris : son 6e tour est commité et le contrôle complet tourne. Ton Ctrl+R n'est plus nécessaire. J'ai tout de même transmis ma consigne à l'agent :
- trier aussi les articles quand le flux renvoie une erreur ;
- refaire le push une fois si un test sans rapport avec sa tâche le bloque.

Je surveille DEMO-129 et DEMO-131 toutes les 5 minutes.";

#[test]
fn messages_that_ask_the_human_for_an_action_of_the_board_are_held_back() {
    let _w = world();
    let held = [
        DEMO_129,
        // DEMO-87, twice
        "La tâche TCK-0004 (DEMO-87) bute encore sur sa limite de revues, cette fois sur un défaut critique. Il faut encore un Ctrl+R de ta part.",
        "Les deux remarques de style sont réglées.\n\n**Tu fais Ctrl+R sur DEMO-87 ?** Je le recommande.",
        // DEMO-98, twice
        "Il reste juste ton geste : **Ctrl+R sur DEMO-98** dans le board. Quand elle repart, je lui demande de pousser sa version actuelle.",
        "Puis choisis DEMO-98 et appuie sur Ctrl+R.",
        // DEMO-87: the key on a line of its own
        "**Ton geste :** sur le board, choisis DEMO-87, puis fais Ctrl+R.",
        // DEMO-95: a numbered list
        "**Je te propose un ordre :**\n1. **Ctrl+R sur DEMO-95 tout de suite.** Je lui fais refaire ses captures.",
        // DEMO-108: approve, in words
        "Puis choisis DEMO-108 et approuve-la. Pas Ctrl+R : il relancerait sa revue.",
        // DEMO-86: what the board does not reserve to the human
        "Je ne peux pas la relancer de mon côté : le board réserve ce geste à toi.",
        // A coordinator of the replay, with the rules as they were: it asks leave for a round it may start itself.
        "Ton amendement A1 enlève bien les critères 2 et 5.\n\n1. Je renvoie la revue à l'agent pour un tour de plus, centré sur le tri des articles ? Je le recommande.",
        // A command to type, and the same in English.
        "Lance `herdr-projects retry DEMO-129` dans ton terminal.",
        "Could you run board approve DEMO-129 --anyway? I recommend yes.",
        "DEMO-129 waits for you: press ctrl-r on it.",
        // The review of PRJ-2: ordinary requests to retry, send back, end, and a command with a flag before its verb.
        "Réessaie DEMO-129.",
        "Jean, renvoie la revue de DEMO-129 à son agent.",
        "Je te laisse terminer DEMO-129.",
        "Peux-tu corriger la revue avec herdr-projects --json review DEMO-129 ?",
    ];
    for m in held { assert!(asks_board_action(m).is_some(), "should be held back: {m}"); }
    assert_eq!(asks_board_action(DEMO_129).unwrap(), "il faut un ctrl+r de ta part", "the first sentence that asks");
}

#[test]
fn a_real_decision_a_report_of_what_was_done_and_a_key_no_longer_needed_pass() {
    let _w = world();
    let pass = [
        DEMO_129_LATER,
        // Business questions, with recommendations.
        "1. **Acme (TCK-0005) :** on garde la remise de 5 % sur les commandes groupées ? Je recommande oui.\n2. **Acme :** je prépare les deux questions à leur équipe par /message, et tu décides de l'envoi ? Je recommande oui.",
        // Another program's key, in another program's terminal.
        "**Question 1 :** acceptes-tu que le Mac tue la deuxième copie du script ? Ma recommandation est oui. Tu peux aussi faire Ctrl-C toi-même dans son terminal herdr sur le Mac.",
        // What the coordinator did itself.
        "J'ai relancé DEMO-129 avec board retry : l'agent corrige le défaut majeur. J'ai approuvé DEMO-131 avec --anyway, sa CI est verte.",
        "DEMO-87 travaille en ce moment même. 1. On le laisse finir ce tour ? Ma recommandation : oui. L'autre voie serait de l'arrêter (`board stop DEMO-87`) pour le fusionner tout de suite.",
        // Real decisions: production, someone outside, money.
        "Je fusionne la migration qui retire une colonne en production ? C'est irréversible. Je recommande oui.",
        "Veux-tu que j'envoie le résultat au client par /message ? Je recommande oui.",
        "Donner ton accord à la migration DEMO-86 quand elle le demandera.",
        // The review of PRJ-2: a business decision, the command being the coordinator's own next step.
        "Quelle durée de rétention veux-tu retenir avant que je lance board tell DEMO-129 pour transmettre la règle métier ?",
        // Requests that are not actions of the board.
        "Peux-tu corriger le texte du PRD avant que je le soumette ?",
        "Tu termines la relecture du PRD ce soir ?",
        // What was done, with something the human may look at.
        "J'ai relancé DEMO-129 avec board retry, tu peux suivre son avancée sur le board.",
        "DEMO-129 a été renvoyée pour un dernier tour ; tu peux lire sa revue dans le board.",
    ];
    for m in pass { assert_eq!(asks_board_action(m), None, "should pass: {m}"); }
}

#[test]
fn the_guard_holds_back_only_under_approve_coordinator_yes_and_tells_the_coordinator_to_do_it_itself() {
    let w = world();
    let input = json!({ "hook_event_name": "Stop", "session_id": "s-guard-1", "last_assistant_message": DEMO_129 });
    assert_eq!(decision(&input, false), None, "under no, the message goes to the human as before");
    let d = decision(&input, true).expect("held back");
    assert_eq!(d.s("decision"), "block");
    for words in ["Held back", "Do it yourself now", "board retry <id>", "board approve <id> [--anyway]", "Ask the human only for a real decision", "il faut un ctrl+r de ta part"] { assert!(d.s("reason").contains(words), "{words}: {}", d.s("reason")); }
    assert_eq!(decision(&json!({ "last_assistant_message": DEMO_129_LATER }), true), None);
    // No message in its input (an older Claude Code): its last one is read in its conversation.
    let file = w.base.join("coordinator.jsonl");
    let line = |role: &str, content: Value| json!({ "type": role, "timestamp": "2026-01-05T10:00:00.000Z", "message": { "id": "m1", "role": role, "content": content, "stop_reason": "end_turn" } }).to_string();
    std::fs::write(&file, [line("user", json!("Board: DEMO-129 needs you")), line("assistant", json!([{ "type": "text", "text": DEMO_129 }]))].join("\n") + "\n").unwrap();
    assert!(decision(&json!({ "transcript_path": file.display().to_string() }), true).is_some());
    assert_eq!(decision(&json!({ "transcript_path": w.base.join("none.jsonl").display().to_string() }), true), None, "nothing to read: it passes");
}

#[test]
fn a_claude_code_coordinator_starts_with_the_guard_as_a_stop_hook_and_another_program_without() {
    let w = world();
    let dir = w.base.join("coord");
    let args = launch_args("claude", &dir).unwrap();
    assert_eq!(args[0], "--settings");
    let hooks: Value = serde_json::from_str(&read(std::path::Path::new(&args[1]))).unwrap();
    let one = hooks["hooks"]["Stop"][0]["hooks"][0].clone();
    assert!(one.s("command").ends_with("herdr-projects' coordinator-guard") || one.s("command").ends_with("herdr-projects coordinator-guard"), "{}", one.s("command"));
    assert!(launch_args("codex", &dir).unwrap().is_empty());
}

#[test]
fn the_rules_tell_a_coordinator_to_act_itself_under_yes_and_stay_as_they_were_otherwise() {
    let _w = world();
    let before = rules("/b");
    assert!(!before.contains("approve.coordinator is yes"));
    assert!(before.contains("Existing tasks: act on them only when the human asks (except in an autopilot wake, within the settings board autopilot show gives):"));
    assert!(before.contains("tell them what failed and what it found, and only when they then say to merge it in spite of that: board approve <id> --anyway."));
    let over_check = "with GitHub's checks green on its commit and its review passed, merges with a reason: board approve <id> --anyway --why";
    assert!(before.contains(over_check));
    cli(&["set", "approve.coordinator", "yes"]).unwrap();
    let after = rules("/b");
    assert!(after.contains(over_check) && after.contains("a failed check of the board: with --why, GitHub's checks green"));
    assert!(after.contains("- approve.coordinator is yes: the human lets you say their yes in their place"));
    assert!(after.contains("Never ask the human for an action of the board you can do yourself"));
    for cmd in ["board retry <id>", "board review <id>", "board fix <id>", "board approve <id>, board approve <id> --anyway", "board finish <id>", "board tell <id> <text>"] { assert!(after.contains(cmd), "{cmd}"); }
    assert!(after.contains(&format!("such as {} or {}", sw::board::keys::key_name("sendBack"), sw::board::keys::key_name("yes"))));
    assert!(after.contains("act on them only when the human asks (except in an autopilot wake, within the settings board autopilot show gives; and on your own under approve.coordinator yes, as said below)"));
    assert!(after.contains("under approve.coordinator yes that choice is yours, as said below: board approve <id> --anyway"));
    assert!(!after.contains("only when they then say to merge it in spite of that"));
    cli(&["set", "approve.coordinator", "no"]).unwrap();
    assert_eq!(rules("/b"), before, "no: the rules as they were, word for word");
}

#[test]
fn the_board_starts_a_claude_code_coordinator_with_the_guard() {
    let w = world_with(Opts { repo: true, settings: json!({ "coordinator.agent": "claude", "review.when": "never" }), ..Default::default() });
    let home = w.base.join("home-coord");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("HERDR_PROJECTS_COORDINATOR_DIR", &home) };
    w.script(json!({ "coordinator": [{ "said": "Hello." }] }));
    sw::coordinator::requests::send(&w.root, "hello", false, "", &w.socket).unwrap();
    flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); });
    let agent = w.state().arr("panes").iter().find(|p| p.at("agent").is_object()).map(|p| p.at("agent").clone()).unwrap();
    let args: Vec<String> = agent.arr("args").iter().map(text).collect();
    let at = args.iter().position(|a| a == "--settings").expect("a settings file");
    assert!(args[at + 1].ends_with("guard.json"), "{args:?}");
    assert!(read(std::path::Path::new(&args[at + 1])).contains("coordinator-guard"));
}

/// Review round 2, under the scope Jean's side chose (amendment A1, option A): the whole message is read. A request
/// for an action of the board is held back wherever the task or the command stands in the message; a question where the
/// coordinator announces its own next step, or one about production, money or a business rule, passes.
#[test]
fn every_request_for_an_action_of_the_board_is_held_back_wherever_the_task_or_the_command_stands() {
    let _w = world();
    let context = ["DEMO-129 est à sa limite de revue.", "DEMO-129 est prêt.", "La review d'demo-board/129 a échoué.", "Le board attend sur DEMO-129."];
    let asks = ["Lance retry.", "Approuve.", "Relance-la.", "Renvoie la revue.", "Réessaie.", "Tu la relances ?", "Je la relance ?", "Tu l'approuves ?", "Je renvoie la revue à l'agent pour un tour de plus, centré sur l'ordre dans lequel les sockets voient la coupure ?"];
    for c in context { for a in asks {
        for m in [format!("{c} {a}"), format!("{c}\n\n{a}"), format!("{a} {c}")] { assert!(asks_board_action(&m).is_some(), "should be held back: {m}"); }
    } }
    for cmd in ["herdr-projects fix DEMO-129", "herdr-projects --json review DEMO-129", "board retry DEMO-129", "/home/me/.herdr-projects/data/bin/herdr-projects approve DEMO-129 --anyway"] {
        for ask in ["Peux-tu exécuter cette commande ?", "Lance cette commande :", "Tape ceci dans ton terminal.", "Can you run this?"] {
            for m in [format!("{ask}\n\n```\n{cmd}\n```"), format!("{ask} `{cmd}`")] { assert!(asks_board_action(&m).is_some(), "should be held back: {m}"); }
        }
    }
}

#[test]
fn a_question_that_announces_the_coordinators_own_next_step_or_is_about_production_money_or_a_business_rule_passes() {
    let _w = world();
    let questions = ["Veux-tu garder les données dix ans", "Quelle durée de rétention veux-tu retenir", "Tu valides le devis de 500 €", "On applique cette règle métier à Acme", "Je pousse la migration en production ce soir"];
    let next = ["avant que je lance board tell DEMO-129 pour transmettre cette règle métier", "puis je lance herdr-projects approve DEMO-129", "et ensuite je relance DEMO-129", "pour que je renvoie la revue d'DEMO-129 avec ta réponse", ""];
    for q in questions { for n in next {
        let m = format!("{q}{}{n} ? Je recommande oui.", if n.is_empty() { "" } else { " " });
        assert_eq!(asks_board_action(&m), None, "should pass: {m}");
    } }
    // The review's own two (round 2).
    for m in ["Veux-tu garder les données dix ans avant que je lance board tell DEMO-129 pour transmettre cette règle métier ?", "Veux-tu approuver le devis de 500 € avant que je lance board approve DEMO-129 ?"] { assert_eq!(asks_board_action(m), None, "{m}"); }
}

/// The cases the guard knowingly leaves as they are (listed in the pull request): the rules carry them.
#[test]
fn the_residual_cases_listed_in_the_pull_request_behave_as_listed() {
    let _w = world();
    // 1. A board verb in a message that names no task, no id, no review, no board: let through.
    assert_eq!(asks_board_action("Relance-la ?"), None);
    // 2. A request written as a plain statement, with no question, order or "you": let through.
    assert_eq!(asks_board_action("Il reste à relancer DEMO-129."), None);
    // 3. A question about production, money or a business rule passes, even with a key in it.
    assert_eq!(asks_board_action("Tu fais Ctrl+R sur DEMO-86 pour appliquer la migration en production ?"), None);
    // 4. A request that is not an action of the board, with a board verb, in a message about a task: held back.
    assert!(asks_board_action("Tu termines la relecture du PRD d'DEMO-129 ?").is_some());
    // 5. A language other than French or English: let through.
    assert_eq!(asks_board_action("¿Puedes reintentar DEMO-129?"), None);
}

/// Review round 3: an order naming its verb (fix, review…) and a key written on another line, the task elsewhere.
#[test]
fn an_order_for_any_board_verb_and_a_key_on_another_line_are_held_back() {
    let _w = world();
    for c in ["DEMO-129 a échoué.", "DEMO-129 attend un nouveau tour."] { for a in ["Lance fix.", "Lance review.", "Lance un retry.", "Fais un fix.", "Run review.", "Lance finish.", "Lance tell."] {
        for m in [format!("{c} {a}"), format!("{a}\n{c}")] { assert!(asks_board_action(&m).is_some(), "should be held back: {m}"); }
    } }
    for ask in ["Peux-tu appuyer sur le raccourci indiqué ?", "Appuie sur la touche ci-dessous.", "Can you press the shortcut below?"] {
        for line in ["Raccourci : Ctrl+R sur DEMO-129.", "Ctrl+L sur DEMO-129"] { let m = format!("{ask}\n{line}"); assert!(asks_board_action(&m).is_some(), "should be held back: {m}"); }
    }
    // Its own step said as a statement still asks when it waits on the human's key or gesture.
    for m in ["J'approuve DEMO-129 dès que tu as fait Ctrl+R.", "Je relance DEMO-129 quand tu auras tapé herdr-projects approve DEMO-128."] { assert!(asks_board_action(m).is_some(), "should be held back: {m}"); }
}

/// Review round 3: the coordinator's own next step in another sentence or in brackets leaves the question the human's.
#[test]
fn a_question_whose_own_next_step_stands_in_another_sentence_or_in_brackets_passes() {
    let _w = world();
    for m in [
        "La durée de rétention proposée est de dix ans. Ça te va ? Ensuite je lance board tell DEMO-129 pour transmettre ta réponse.",
        "Veux-tu garder les données dix ans (je lancerai ensuite board tell DEMO-129 pour transmettre ton choix) ?",
        "Tu préfères dix ans ? Je lancerai board tell DEMO-129 avec ta réponse.",
        "On garde dix ans ? Puis je relance DEMO-129 avec la règle.",
        "Ça te convient ? (Je lance HERDR_PROJECTS_REAL=herdr-projects '/home/me/bin/herdr-projects-wrap' tell DEMO-129 juste après.)",
    ] { assert_eq!(asks_board_action(m), None, "should pass: {m}"); }
}

/// A project's coordinator, SHOP-202: what its agent does, as asked.
const SHOP_202_RESUMED: &str = "SHOP-202 tourne de nouveau : l'agent limite son changement aux tests, comme convenu avec moi.\n\nAucune action sur le board.";
/// The same coordinator, TLS-85 and SHOP-202: what was done, what was not, what the agent does next.
const TLS_85: &str = "Retour à l'agent pour TLS-85, sur l'unique défaut bloquant (une image de plus de 5 Mo passait l'import). SHOP-202 tourne de nouveau, tes deux changements de configuration étant faits.\n\n- **TLS-85.**\n  - L'import refusera toute image trop lourde, trop large ou dans un format inconnu, même compressée.\n  - Un test par cas est demandé à l'agent.\n  - Pas de fusion forcée : le défaut touche les données des clients.\n- **SHOP-202.** Tes deux changements sont vérifiés :\n  - le script de sauvegarde prend l'option `--dry-run` ;\n  - la file d'attente garde ses messages une heure.\n\n  L'agent rebase sa branche, lance ses tests, puis termine pour la revue et la fusion.\n\nSent TLS-85's review back to its agent; told SHOP-202's agent.";
/// The same coordinator, SHOP-202: nothing asked of the human, what its agent does next.
const SHOP_202_UNBLOCKED: &str = "Aucune décision de ta part pour SHOP-202 : je l'ai remise en route en limitant son changement aux tests.\n\n- **Ce que la revue bloquait.**\n  1. L'agent avait sorti ses fichiers de test du plafond de taille pour passer en correctif. Le plafond est de 3 fichiers et 80 lignes ; sa branche en touche 11 pour 190 lignes. La revue a refusé, car c'était changer une règle sans ton accord.\n  2. La recette manuelle `panier` suppose une base vide, et on ne la change que par une proposition.\n- **Mon choix.** Pas d'exception, pas de ticket de plus. Seuls les tests de demo-shop changent : leurs données, l'outil `demo-cli` et leur nettoyage. Tout le reste revient à main, la recette manuelle comprise, qui marche toujours.\n- **La suite.** L'agent reprend sa fiche sur ce périmètre, sous le plafond. Il relance ses tests, puis se termine pour la revue. S'il dépasse encore, il me liste les fichiers en trop, sans rien contourner.\n\nTold SHOP-202's agent.";
/// APP-18: messages of a coordinator held back though they only said what was done (by it, by an agent), what it did
/// not do, or that nothing is asked; the real requests beside them are still held back.
#[test]
fn a_report_of_what_the_coordinator_or_an_agent_does_a_negation_or_nothing_asked_passes() {
    let _w = world();
    for m in [
        SHOP_202_RESUMED, TLS_85, SHOP_202_UNBLOCKED,
        "J'ai rendu TLS-85 à son agent. Je n'ai pas forcé la fusion. L'agent rebase sa branche, lance ses tests, puis termine pour la revue.",
        "SHOP-202 n'attend rien de toi. L'agent reprend sa fiche. Il relance ses tests, puis termine pour la revue.",
        "L'agent relance la CI sur DEMO-12. Il termine pour la revue ensuite.",
        "Je n'ai pas relancé DEMO-12 : son agent travaille encore.",
        "DEMO-12 n'attend rien de toi : l'agent relancera sa revue lui-même.",
    ] { assert_eq!(asks_board_action(m), None, "should pass: {m}"); }
    for m in [
        "DEMO-12 est prête. Approuve-la.",
        "Relance DEMO-12.",
        "DEMO-12 attend : tape ctrl+r dessus.",
        "Il te faut lancer board retry DEMO-12.",
        "L'agent a fini DEMO-12. Relance DEMO-12 ?",
        "Rien fait sur le board. Approuve DEMO-12.",
        "DEMO-12 est prête, approuve DEMO-12.",
        "L'agent a fini, relance DEMO-12 : sa revue attend.",
        "Je n'ai pas relancé DEMO-12, relance-la.",
        "L'agent attend : lance board retry DEMO-12.",
        // Review of APP-18: a request after a comma, behind what an agent or a task did, and after "nothing to do".
        "L'agent a fini, tape ctrl+r.",
        "Il a fini, tape ctrl+r sur DEMO-12.",
        "L'agent a fini, relance la revue.",
        "DEMO-12 a fini sa revue, approuve.",
        "DEMO-12 a fini, relance.",
        "Aucune action de l'agent possible, relance DEMO-12 toi-même.",
        "Il n'y a rien à faire pour l'agent, approuve DEMO-12.",
        "Rien à faire sur DEMO-12 sauf : tape ctrl+r.",
        // Review round 2: other verbs in the first clause, and a request joined by "et" (coordinator_guard_props.rs: all).
        "L'agent s'est arrêté, relance la revue.", "DEMO-12 s'est arrêtée, relance la revue.", "The agent finished, retry the review.",
        "It finished, retry the review.", "L'agent bloque, relance la revue.", "L'agent plante, relance la revue.",
        "Rien à faire de son côté et relance DEMO-12.", "Rien à faire pour l'agent et approuve DEMO-12.", "Aucune action de l'agent et tape ctrl+r sur DEMO-12.",
        // Review round 3: a word before the request ("maintenant", "now"; coordinator_guard_props.rs: any word).
        "L'agent a fini, maintenant relance la revue.", "The agent finished, now retry the review.", "L'agent s'est arrêté, maintenant approuve DEMO-12.",
    ] { assert!(asks_board_action(m).is_some(), "should be held back: {m}"); }
}
