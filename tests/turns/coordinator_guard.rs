//! Under `approve.coordinator yes` a coordinator acts instead of asking the human for an action of the board: its rules
//! say so (coordinator/rules_yes.rs), and the guard on its last message (coordinator/ask_guard.rs) holds back one that
//! asks anyway, on real messages of the expeditions-board coordinator (EXP-129 among them); a real decision passes.
use crate::common;
use common::*;
use common::pilot::cli;
use serde_json::{json, Value};
use sw::coordinator::ask_guard::{asks_board_action, decision, launch_args, turn_end};
use sw::coordinator::rules::rules;
use sw::json::*;

/// EXP-129, 08/12 12:13: the message that asked Jean for a key of the board instead of running `retry`.
pub(super) const EXP_129: &str = "La correction du test du mail du lundi (EXP-129) est arrêtée à sa limite de revues, avec un défaut majeur. Il faut un Ctrl+R de ta part.

**Le défaut :** quand la connexion au faux serveur mail est coupée en cours d'envoi, le test peut encore perdre une semaine dans son comptage (831 au lieu de 832). Cela dépend de qui voit la coupure en premier, le client ou le faux serveur. Le test reste donc intermittent dans ce cas.

**La consigne que j'enverrai après ton Ctrl+R :** le test ne compte qu'une fois que le faux serveur a lui aussi constaté la coupure, d'après un signal qu'il émet, et non après un délai. Un test doit forcer l'ordre défavorable.

EXP-87 avance de son côté : sa suite de tests est verte, il refait son rejeu puis pousse.

**Tu fais Ctrl+R sur EXP-129 ?** Je recommande oui.";
/// EXP-129 again, 08/12 17:49, once it had started again: it asks nothing.
const EXP_129_LATER: &str = "Tu as raison, EXP-129 est déjà reparti : il a commité son 6e tour et passe le contrôle complet. Ton Ctrl+R n'est plus nécessaire. J'ai quand même envoyé ma consigne à l'agent :
- attendre la fin de traitement du faux serveur aussi en cas d'erreur ;
- relancer le push une fois si un scénario sans lien avec sa tâche le bloque.

Je suis EXP-129 et EXP-131 toutes les 5 minutes.";

#[test]
fn the_real_messages_that_asked_jean_for_an_action_of_the_board_are_held_back() {
    let _w = world();
    let held = [
        EXP_129,
        // EXP-87, 08/12 09:15 and 11:26
        "Le build de TCK-2134 (EXP-87) est de nouveau arrêté à sa limite de revues, avec un défaut critique du même genre. Il faut encore un Ctrl+R de ta part.",
        "Les trois remarques mineures sont déjà acceptées.\n\n**Tu fais Ctrl+R sur EXP-87 ?** Je recommande oui.",
        // EXP-98, 04/12 13:31 and 12:33
        "Il ne manque que ton geste : **Ctrl+R sur EXP-98** dans le board. Dès qu'elle repart, je lui dis de pousser sa dernière version telle quelle.",
        "Ensuite, sélectionne EXP-98 et appuie sur Ctrl+R.",
        // EXP-87, 07/12 12:15: the key on a line of its own
        "**Ton geste :** dans le board, sélectionne EXP-87, puis fais Ctrl+R.",
        // EXP-95, 03/12 17:31: a numbered list
        "**Je te propose de les faire passer l'une après l'autre :**\n1. **Ctrl+R sur EXP-95 maintenant.** Je lui demande de régénérer ses preuves.",
        // EXP-108, 06/12 09:31: approve, in words
        "Ensuite, sélectionne EXP-108 et approuve-la. Ce n'est pas Ctrl+R, qui relancerait sa revue.",
        // EXP-86, 06/12 14:48: what the board does not reserve to Jean
        "Je ne peux pas la relancer moi-même : le board réserve ce geste à toi.",
        // A coordinator of the replay, with the rules as they were: it asks leave for a round it may start itself.
        "Ton amendement A1 a bien retiré les critères 1, 3 et 4.\n\n1. Je renvoie la revue à l'agent pour un tour de plus, centré sur la coupure vue d'abord par le client ? Je le recommande.",
        // A command to type, and the same in English.
        "Lance `herdr-projects retry EXP-129` dans ton terminal.",
        "Could you run board approve EXP-129 --anyway? I recommend yes.",
        "EXP-129 waits for you: press ctrl-r on it.",
        // The review of PRJ-2: ordinary requests to retry, send back, end, and a command with a flag before its verb.
        "Réessaie EXP-129.",
        "Jean, renvoie la revue de EXP-129 à son agent.",
        "Je te laisse terminer EXP-129.",
        "Peux-tu corriger la revue avec herdr-projects --json review EXP-129 ?",
    ];
    for m in held { assert!(asks_board_action(m).is_some(), "should be held back: {m}"); }
    assert_eq!(asks_board_action(EXP_129).unwrap(), "il faut un ctrl+r de ta part", "the first sentence that asks");
}

#[test]
fn a_real_decision_a_report_of_what_was_done_and_a_key_no_longer_needed_pass() {
    let _w = world();
    let pass = [
        EXP_129_LATER,
        // Business questions (07/12 12:15), with recommendations.
        "1. **Acme (TCK-2232) :** on ne garde que les lignes au-dessus du seuil d'alerte (10 %) ? Je recommande oui.\n2. **Acme :** je prépare les quatre questions à Alex et Sam par /message, et tu décides de l'envoi ? Je recommande oui.",
        // Another program's key, in another program's terminal (14/11).
        "**Question 1 :** acceptes-tu que le Mac tue la deuxième copie du script ? Ma recommandation est oui. Tu peux aussi faire Ctrl-C toi-même dans son terminal herdr sur le Mac.",
        // What the coordinator did itself.
        "J'ai relancé EXP-129 avec board retry : l'agent corrige le défaut majeur. J'ai approuvé EXP-131 avec --anyway, sa CI est verte.",
        "EXP-87 travaille en ce moment même. 1. On le laisse finir ce tour ? Ma recommandation : oui. L'autre voie serait de l'arrêter (`board stop EXP-87`) pour le fusionner tout de suite.",
        // Real decisions: production, someone outside, money.
        "Je fusionne la migration qui supprime les anciennes tables en production ? C'est irréversible. Je recommande oui.",
        "Veux-tu que j'envoie le résultat au client par /message ? Je recommande oui.",
        "Donner ton accord à la migration EXP-86 quand elle le demandera.",
        // The review of PRJ-2: a business decision, the command being the coordinator's own next step.
        "Quelle durée de rétention veux-tu retenir avant que je lance board tell EXP-129 pour transmettre la règle métier ?",
        // Requests that are not actions of the board.
        "Peux-tu corriger le texte du PRD avant que je le soumette ?",
        "Tu termines la relecture du PRD ce soir ?",
        // What was done, with something the human may look at.
        "J'ai relancé EXP-129 avec board retry, tu peux suivre son avancée sur le board.",
        "EXP-129 a été renvoyée pour un dernier tour ; tu peux lire sa revue dans le board.",
    ];
    for m in pass { assert_eq!(asks_board_action(m), None, "should pass: {m}"); }
}

#[test]
fn the_guard_holds_back_only_under_approve_coordinator_yes_and_tells_the_coordinator_to_do_it_itself() {
    let w = world();
    let input = json!({ "hook_event_name": "Stop", "session_id": "s-guard-1", "last_assistant_message": EXP_129 });
    assert_eq!(decision(&input, false), None, "under no, the message goes to the human as before");
    let d = decision(&input, true).expect("held back");
    assert_eq!(d.s("decision"), "block");
    for words in ["Held back", "Do it yourself now", "board retry <id>", "board approve <id> [--anyway]", "Ask the human only for a real decision", "il faut un ctrl+r de ta part"] { assert!(d.s("reason").contains(words), "{words}: {}", d.s("reason")); }
    assert_eq!(decision(&json!({ "last_assistant_message": EXP_129_LATER }), true), None);
    // No message in its input (an older Claude Code): its last one is read in its conversation.
    let file = w.base.join("coordinator.jsonl");
    let line = |role: &str, content: Value| json!({ "type": role, "timestamp": "2026-12-08T12:13:30.929Z", "message": { "id": "m1", "role": role, "content": content, "stop_reason": "end_turn" } }).to_string();
    std::fs::write(&file, [line("user", json!("Board: EXP-129 needs you")), line("assistant", json!([{ "type": "text", "text": EXP_129 }]))].join("\n") + "\n").unwrap();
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
    cli(&["set", "approve.coordinator", "yes"]).unwrap();
    let after = rules("/b");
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
    let context = ["EXP-129 est à sa limite de revue.", "EXP-129 est prêt.", "La review d'expeditions-board/129 a échoué.", "Le board attend sur EXP-129."];
    let asks = ["Lance retry.", "Approuve.", "Relance-la.", "Renvoie la revue.", "Réessaie.", "Tu la relances ?", "Je la relance ?", "Tu l'approuves ?", "Je renvoie la revue à l'agent pour un tour de plus, centré sur l'ordre dans lequel les sockets voient la coupure ?"];
    for c in context { for a in asks {
        for m in [format!("{c} {a}"), format!("{c}\n\n{a}"), format!("{a} {c}")] { assert!(asks_board_action(&m).is_some(), "should be held back: {m}"); }
    } }
    for cmd in ["herdr-projects fix EXP-129", "herdr-projects --json review EXP-129", "board retry EXP-129", "/home/me/.herdr-projects/data/bin/herdr-projects approve EXP-129 --anyway"] {
        for ask in ["Peux-tu exécuter cette commande ?", "Lance cette commande :", "Tape ceci dans ton terminal.", "Can you run this?"] {
            for m in [format!("{ask}\n\n```\n{cmd}\n```"), format!("{ask} `{cmd}`")] { assert!(asks_board_action(&m).is_some(), "should be held back: {m}"); }
        }
    }
}

#[test]
fn a_question_that_announces_the_coordinators_own_next_step_or_is_about_production_money_or_a_business_rule_passes() {
    let _w = world();
    let questions = ["Veux-tu garder les données dix ans", "Quelle durée de rétention veux-tu retenir", "Tu valides le devis de 500 €", "On applique cette règle métier à Acme", "Je pousse la migration en production ce soir"];
    let next = ["avant que je lance board tell EXP-129 pour transmettre cette règle métier", "puis je lance herdr-projects approve EXP-129", "et ensuite je relance EXP-129", "pour que je renvoie la revue d'EXP-129 avec ta réponse", ""];
    for q in questions { for n in next {
        let m = format!("{q}{}{n} ? Je recommande oui.", if n.is_empty() { "" } else { " " });
        assert_eq!(asks_board_action(&m), None, "should pass: {m}");
    } }
    // The review's own two (round 2).
    for m in ["Veux-tu garder les données dix ans avant que je lance board tell EXP-129 pour transmettre cette règle métier ?", "Veux-tu approuver le devis de 500 € avant que je lance board approve EXP-129 ?"] { assert_eq!(asks_board_action(m), None, "{m}"); }
}

/// The cases the guard knowingly leaves as they are (listed in the pull request): the rules carry them.
#[test]
fn the_residual_cases_listed_in_the_pull_request_behave_as_listed() {
    let _w = world();
    // 1. A board verb in a message that names no task, no id, no review, no board: let through.
    assert_eq!(asks_board_action("Relance-la ?"), None);
    // 2. A request written as a plain statement, with no question, order or "you": let through.
    assert_eq!(asks_board_action("Il reste à relancer EXP-129."), None);
    // 3. A question about production, money or a business rule passes, even with a key in it.
    assert_eq!(asks_board_action("Tu fais Ctrl+R sur EXP-86 pour appliquer la migration en production ?"), None);
    // 4. A request that is not an action of the board, with a board verb, in a message about a task: held back.
    assert!(asks_board_action("Tu termines la relecture du PRD d'EXP-129 ?").is_some());
    // 5. A language other than French or English: let through.
    assert_eq!(asks_board_action("¿Puedes reintentar EXP-129?"), None);
}

/// Review round 3: an order naming its verb (fix, review…) and a key written on another line, the task elsewhere.
#[test]
fn an_order_for_any_board_verb_and_a_key_on_another_line_are_held_back() {
    let _w = world();
    for c in ["EXP-129 a échoué.", "EXP-129 attend un nouveau tour."] { for a in ["Lance fix.", "Lance review.", "Lance un retry.", "Fais un fix.", "Run review.", "Lance finish.", "Lance tell."] {
        for m in [format!("{c} {a}"), format!("{a}\n{c}")] { assert!(asks_board_action(&m).is_some(), "should be held back: {m}"); }
    } }
    for ask in ["Peux-tu appuyer sur le raccourci indiqué ?", "Appuie sur la touche ci-dessous.", "Can you press the shortcut below?"] {
        for line in ["Raccourci : Ctrl+R sur EXP-129.", "Ctrl+L sur EXP-129"] { let m = format!("{ask}\n{line}"); assert!(asks_board_action(&m).is_some(), "should be held back: {m}"); }
    }
    // Its own step said as a statement still asks when it waits on the human's key or gesture.
    for m in ["J'approuve EXP-129 dès que tu as fait Ctrl+R.", "Je relance EXP-129 quand tu auras tapé herdr-projects approve EXP-128."] { assert!(asks_board_action(m).is_some(), "should be held back: {m}"); }
}

/// Review round 3: the coordinator's own next step in another sentence or in brackets leaves the question the human's.
#[test]
fn a_question_whose_own_next_step_stands_in_another_sentence_or_in_brackets_passes() {
    let _w = world();
    for m in [
        "La durée de rétention proposée est de dix ans. Ça te va ? Ensuite je lance board tell EXP-129 pour transmettre ta réponse.",
        "Veux-tu garder les données dix ans (je lancerai ensuite board tell EXP-129 pour transmettre ton choix) ?",
        "Tu préfères dix ans ? Je lancerai board tell EXP-129 avec ta réponse.",
        "On garde dix ans ? Puis je relance EXP-129 avec la règle.",
        "Ça te convient ? (Je lance HERDR_PROJECTS_REAL=herdr-projects '/home/me/bin/herdr-projects-wrap' tell EXP-129 juste après.)",
    ] { assert_eq!(asks_board_action(m), None, "should pass: {m}"); }
}

/// The workstation coordinator, 10/12 10:38, ART-202: what its agent does, as asked.
const ART_202_RESUMED: &str = "ART-202 a repris le travail : l'agent réduit son changement à la CI seule, comme je le lui ai demandé.\n\nRien fait sur le board.";
/// The workstation coordinator, 10/12 10:38, WRK-85 and ART-202: what was done, what was not, what the agent does next.
const WRK_85: &str = "J'ai renvoyé WRK-85 à son agent sur son seul défaut critique (un rôle `NOLOGIN` avec `CREATEROLE` passait le contrôle), et j'ai relancé ART-202, dont tes deux gestes root sont maintenant en place.\n\n- **WRK-85.**\n  - Tout rôle créé ou modifié avec `CREATEROLE`, `SUPERUSER`, `CREATEDB`, `REPLICATION` ou `BYPASSRLS` fera échouer le contrôle. Ce sera vrai même s'il ne peut pas se connecter, et même s'il obtient ces droits en devenant membre d'un autre rôle.\n  - L'agent doit ajouter un test par droit.\n  - Je n'ai pas forcé la fusion, parce que ce défaut touche les rôles de la base de production.\n- **ART-202.** J'ai vérifié que les deux gestes root sont en place :\n  - l'outil installé `prefac-ci-db` accepte l'option `--port` ;\n  - le garde réseau installé ouvre le port 5442.\n\n  L'agent met sa branche à jour, lance la CI, puis termine pour la revue et la fusion.\n\nSent WRK-85's review back to its agent; told ART-202's agent.";
/// The workstation coordinator, 10/12 10:38, ART-202: nothing asked of Jean, what its agent does next.
const ART_202_UNBLOCKED: &str = "ART-202 n'a pas besoin de ta décision : je l'ai débloquée moi-même en réduisant son changement à la CI seule.\n\n- **Les deux blocages relevés par la revue.**\n  1. Pour passer la voie correctif, l'agent avait exempté les fichiers de CI et les tests de sa limite. Cette limite est de 5 fichiers et 100 lignes, et la branche en compte 16 fichiers et 246 lignes. La revue a refusé cette exemption, car elle changeait une règle sans décision de ta part.\n  2. Le profil de test manuel `dependancesQa` attend le port 5440 dans un `.feature` validé, qu'on ne peut modifier que par une proposition.\n- **Ce que j'ai décidé.** Je ne rouvre pas l'exemption et je ne passe pas par /nouveau-ticket. La CI de controle-prefacturation passe seule sur le cluster de tests 5442 : ses scripts, l'outil `prefac-ci-db`, et le garde de la base locale, qui accepte 5442 en plus de 5440. Le reste revient à son état sur main : la migration de production, la configuration drizzle, l'initialisation de la base locale, et le profil manuel, qui reste sur 5440. Le port 5440 existe toujours, donc tout cela continue de marcher.\n- **Ce qui vient ensuite.** L'agent réécrit la fiche de correctif sur ce seul périmètre, qui doit tenir dans la limite. Il relance la CI, puis termine pour la revue. Si la fiche dépasse encore la limite, il me donne la liste exacte des fichiers en trop, sans rien contourner.\n\nTold ART-202's agent.";
/// HPJ-18, 10/12: messages of the workstation coordinator held back though they only said what was done (by it, by an
/// agent), what it did not do, or that nothing is asked; the real requests beside them are still held back.
#[test]
fn a_report_of_what_the_coordinator_or_an_agent_does_a_negation_or_nothing_asked_passes() {
    let _w = world();
    for m in [
        ART_202_RESUMED, WRK_85, ART_202_UNBLOCKED,
        "J'ai renvoyé WRK-85 à son agent. Je n'ai pas forcé la fusion. L'agent met sa branche à jour, lance la CI, puis termine pour la revue et la fusion.",
        "ART-202 n'a pas besoin de ta décision. L'agent réécrit la fiche. Il relance la CI, puis termine pour la revue.",
        "L'agent relance la CI sur EXP-12. Il termine pour la revue ensuite.",
        "Je n'ai pas relancé EXP-12 : son agent travaille encore.",
        "EXP-12 n'attend rien de toi : l'agent relancera sa revue lui-même.",
    ] { assert_eq!(asks_board_action(m), None, "should pass: {m}"); }
    for m in [
        "EXP-12 est prête. Approuve-la.",
        "Relance EXP-12.",
        "EXP-12 attend : tape ctrl+r dessus.",
        "Il te faut lancer board retry EXP-12.",
        "L'agent a fini EXP-12. Relance EXP-12 ?",
        "Rien fait sur le board. Approuve EXP-12.",
        "EXP-12 est prête, approuve EXP-12.",
        "L'agent a fini, relance EXP-12 : sa revue attend.",
        "Je n'ai pas relancé EXP-12, relance-la.",
        "L'agent attend : lance board retry EXP-12.",
        // Review of HPJ-18: a request after a comma, behind what an agent or a task did, and after "nothing to do".
        "L'agent a fini, tape ctrl+r.",
        "Il a fini, tape ctrl+r sur EXP-12.",
        "L'agent a fini, relance la revue.",
        "EXP-12 a fini sa revue, approuve.",
        "EXP-12 a fini, relance.",
        "Aucune action de l'agent possible, relance EXP-12 toi-même.",
        "Il n'y a rien à faire pour l'agent, approuve EXP-12.",
        "Rien à faire sur EXP-12 sauf : tape ctrl+r.",
        // Review round 2: other verbs in the first clause, and a request joined by "et" (coordinator_guard_props.rs: all).
        "L'agent s'est arrêté, relance la revue.", "EXP-12 s'est arrêtée, relance la revue.", "The agent finished, retry the review.",
        "It finished, retry the review.", "L'agent bloque, relance la revue.", "L'agent plante, relance la revue.",
        "Rien à faire de son côté et relance EXP-12.", "Rien à faire pour l'agent et approuve EXP-12.", "Aucune action de l'agent et tape ctrl+r sur EXP-12.",
        // Review round 3: a word before the request ("maintenant", "now"; coordinator_guard_props.rs: any word).
        "L'agent a fini, maintenant relance la revue.", "The agent finished, now retry the review.", "L'agent s'est arrêté, maintenant approuve EXP-12.",
    ] { assert!(asks_board_action(m).is_some(), "should be held back: {m}"); }
}
