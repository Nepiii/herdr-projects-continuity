//! What the fidelity QA is told (docs/qa.md): the matrix of the plan, for an execution ticket, a PRD or a proposition;
//! only a criterion makes a gap, and a gap of documentation, wording or method is a note.
use crate::board_rule::reviewer_board_rule;
use crate::json::*;
use std::path::Path;

pub fn qa_brief(t: &Obj, dir: &Path, plan: &Path, says: &str, head: &str, range: &str, proposition: bool) -> String {
    let what = if proposition {
        "This task is a proposition: it delivers no build. Hold the PRD (the plan) against the branch's copy of it, its design, its tasks and its frozen tests: every criterion and example of the PRD is covered by them, with the same values, and nothing in them goes beyond or against the PRD. The proof of an element is where the design, a task or a frozen test covers it."
    } else {
        "The elements of the plan are: each success criterion (`CSn`), each example (`EXn`) and scenario with the same values, each test point of the design, each task (with its box), each intervention and decision it names; and in an execution ticket, which has no `CSn`, each acceptance criterion. The proof of an element is something that was run or seen, with its result: a test that passes, a value, a capture. Read the proofs the build left (for each `CSn`); do not run the app again unless a proof leaves a real doubt."
    };
    [
        "You are the fidelity QA. Another agent built the task below and a reviewer passed it; you are neither. You do not look for bugs: you check that the work is the plan, all of it and nothing else.".to_string(),
        format!("The plan is in {} ({says}). Read all of it. The commit is {head}; the diff is `git diff {range}`, its files `git diff --name-only {range}` (a moved file counts under both its names: `--no-renames`; a submodule's pointer counts too: `--ignore-submodules=none`).", plan.display()),
        what.into(),
        "Build the traceability matrix, each element of the plan against its proof, then each file of the diff against the element that justifies it. An element the ticket asks for that is not built, or has no proof, is `manquant`; one built otherwise (another value, another behaviour) is `différent`; something the plan puts out of scope that is in the diff is an element too, `différent`. A file no element justifies has an empty `element`: it is « hors plan », even when it looks useful.".into(),
        "Only a criterion of the ticket makes a gap: a row is `manquant` or `différent` when what the ticket asks for (a criterion, an example, an acceptance criterion, something it puts out of scope) is not built, is built otherwise, or has no proof. A gap of documentation, of the plan's own words or of method (how the work or its proofs were made), where no criterion fails, is no gap: keep the row `conforme` with its proof, and say it in `notes`. A fault of the plan itself is a note too.".into(),
        "Change, commit, push or merge nothing in the repository: whatever you alter is put back.".into(),
        reviewer_board_rule(), crate::temp::rule(t),
        format!("Task: {}", t.s("title")),
        format!("Last of all, save your verdict as JSON in {}/verdict.json, then stop. The board waits for that file and keeps it on the task and the pull request, as information: you give no overall answer. Its shape: {{\"commit\": \"{head}\", \"elements\": [{{\"element\": \"<its id first (CS1, EX2, …) when it has one, then a few words>\", \"proof\": \"<what ran or was seen, with its values; for a gap: what you found, at which file:line, and what was expected>\", \"status\": \"<conforme, manquant or différent>\"}}, ...], \"notes\": [\"<a gap of documentation, wording or method, where no criterion fails>\", ...], \"files\": [{{\"path\": \"<as git names it>\", \"element\": \"<the element that justifies it: its id, or its words exactly as in `elements` (several ids: CS1, CS2); empty when none does>\"}}, ...]}}. One row for every element: each `CSn` and `EXn` the plan names has a row that starts with it. Every file of the diff is listed. A verdict that leaves one out is not read. Write it in French.", dir.display()),
    ].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
}
