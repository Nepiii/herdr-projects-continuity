//! The fidelity QA's verdict, read by the board (docs/qa.md): the matrix of each element of the plan against its proof
//! and of each file of the diff against its element, and what of it is a gap; its notes block nothing. Pure: no files,
//! no herdr.
use crate::err::Res;
use crate::json::*;

pub const STATUSES: [&str; 3] = ["conforme", "manquant", "différent"];
pub const OFF_PLAN: &str = "hors plan";
fn ids_in(text: &str, re: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for m in regex::Regex::new(re).unwrap().find_iter(text) { if !out.iter().any(|x| x == m.as_str()) { out.push(m.as_str().to_string()); } }
    out
}
/// The criteria (`CSn`) and examples (`EXn`) a plan names: each has its row in the matrix.
pub fn ids(plan: &str) -> Vec<String> { ids_in(plan, r"\b(?:CS|EX)\d+\b") }
pub fn has_criteria(plan: &str) -> bool { !ids_in(plan, r"\bCS\d+\b").is_empty() }
fn line(v: &Value) -> String { crate::text::squash(v.as_str().unwrap_or("")) }
/// What the QA wrote, for `head`. None: for another commit (ignored). An error: not a whole verdict, so no verdict at all.
pub fn read(raw: &str, head: &str, files: &[String], ids: &[String]) -> Res<Option<Obj>> {
    let j: Value = serde_json::from_str(raw)?;
    let c = j.t("commit").trim().to_lowercase();
    if c.len() < 7 || !head.to_lowercase().starts_with(&c) { return Ok(None); }
    let mut elements = vec![];
    for e in j.arr("elements") {
        let (name, proof, status) = (line(e.at("element")), line(e.at("proof")), line(e.at("status")).to_lowercase());
        if name.is_empty() || !STATUSES.contains(&status.as_str()) { crate::fail!("no valid QA verdict: an element without a name, or with another status than {}", STATUSES.join(", ")); }
        elements.push(json!({ "element": name, "proof": proof, "status": status }));
    }
    if elements.is_empty() { crate::fail!("no valid QA verdict: no element of the plan in the matrix"); }
    let has = |id: &String| elements.iter().any(|e| regex::Regex::new(&format!(r"^{id}\b")).unwrap().is_match(e.s("element")));
    if let Some(id) = ids.iter().find(|id| !has(id)) { crate::fail!("no valid QA verdict: {id} has no row in the matrix"); }
    let names: Vec<&str> = elements.iter().map(|e| e.s("element")).collect();
    let id_of = |name: &str| super::qa::ids(name).into_iter().next().filter(|id| name.starts_with(id.as_str()));
    if let Some(id) = names.iter().filter_map(|n| id_of(n)).find(|id| !ids.contains(id)) { crate::fail!("no valid QA verdict: {id} is not in the plan"); }
    // A file cites a row of the matrix by the row's words or by its id; any other id it names (a decision of the repo,
    // a section of a spec) is no citation, and a file that cites no row is justified by nothing: off the plan, a gap.
    let row_ids: Vec<String> = names.iter().filter_map(|n| id_of(n)).collect();
    // Its words may hold a comma: every run of its parts, as written between commas, is held against the rows.
    let parts = |x: &str| x.split(',').map(str::trim).map(str::to_string).collect::<Vec<String>>();
    let names_n: Vec<String> = names.iter().map(|n| parts(n).join(",")).collect();
    let cites_row = |x: &String| { let p = parts(x); (0..p.len()).any(|a| (a + 1..=p.len()).any(|b| { let run = p[a..b].join(","); names_n.contains(&run) || row_ids.contains(&run) })) };
    let off_plan = |x: &String| x.is_empty() || parts(x).iter().any(|p| p.to_lowercase().starts_with(OFF_PLAN));
    let listed = j.arr("files");
    let mut rows = vec![];
    for f in files {
        let mine: Vec<String> = listed.iter().filter(|x| x.s("path") == f).map(|x| line(x.at("element"))).collect();
        if mine.is_empty() { crate::fail!("no valid QA verdict: {f} is in the diff and not in the matrix"); }
        let off = mine.iter().any(off_plan) || !mine.iter().any(cites_row);
        rows.push(json!({ "path": f, "element": if off { OFF_PLAN.to_string() } else { mine.join(", ") } }));
    }
    // What the QA notes without a criterion failing (documentation, the plan's words, a method): said, never a gap.
    let notes: Vec<String> = j.arr("notes").iter().map(|n| if n.is_string() { line(n) } else { crate::text::squash(&n.to_string()) }).filter(|n| !n.is_empty()).collect();
    Ok(Some(obj(json!({ "elements": elements, "files": rows, "notes": notes }))))
}
/// What keeps a verdict from being conform, one line each: a criterion of the plan not built, built otherwise or
/// without proof, or a file nothing of the plan justifies. A note (`notes`) is never one.
pub fn gaps(v: &Obj) -> Vec<String> {
    let of = |e: &Value| match (e.s("status"), e.s("proof")) {
        ("conforme", "") => Some(format!("{} : conforme sans preuve", e.s("element"))),
        ("conforme", _) => None,
        (s, p) => Some(format!("{} : {s}{}", e.s("element"), if p.is_empty() { String::new() } else { format!(". Constat : {p}") })),
    };
    v.arr("elements").iter().filter_map(of).chain(v.arr("files").iter().filter(|f| f.s("element") == OFF_PLAN).map(|f| format!("{} : hors plan, aucun élément du plan ne justifie ce fichier", f.s("path")))).collect()
}
/// The matrix as a Markdown table: the element first, its status last (what `qa.command` reads).
pub fn matrix(v: &Obj) -> String {
    let cell = |s: &str| s.replace('|', "/");
    let mut out = String::from("| Élément du plan | Preuve dans le build | Statut |\n|---|---|---|\n");
    for e in v.arr("elements") { out += &format!("| {} | {} | {} |\n", cell(e.s("element")), cell(e.s("proof")), e.s("status")); }
    out += "\n| Fichier du diff | Élément qui le justifie |\n|---|---|\n";
    for f in v.arr("files") { out += &format!("| {} | {} |\n", cell(f.s("path")), cell(f.s("element"))); }
    out
}
