# Règles de code et leurs contrôles

Une ligne par règle écrite qui a un contrôle automatique. Le relecteur lit cette table pour savoir quelles règles sont déjà imposées.

| Règle | Écrite dans | Contrôle | Dépôt et chemin |
|---|---|---|---|
| Board multi-machines : toute référence à une tâche que la CLI affiche (list texte et JSON, details, refus d'ambiguïté, tell et son refus, delegate, archive), reprise telle quelle sur sa machine ou ici, désigne la même tâche ou un refus, jamais une autre, y compris quand le registre des machines change entre l'action et l'affichage ; un nom de machine en collision est refusé, en lecture comme en action | `docs/other-machines.md` (Every machine from the command line) | `every_task_printed_and_taken_back_is_the_same_task_or_a_refusal` et `a_refusal_of_tell_keeps_its_id_when_the_registry_changes_before_it_is_printed` (F13 de herdr-projects/112) | `herdr-projects:tests/cli_rest/same_task.rs` |
