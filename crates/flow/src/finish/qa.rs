//! The fidelity QA after a review that passed (docs/qa.md): an agent of its own holds the work against the task's plan,
//! and the board keeps its matrix. Its verdict is information, on the task and on the pull request: it blocks nothing.
//! A conform one is kept for a later head where no file of the branch changed since (a merge of main, proof_at.rs).
use super::qa_brief::qa_brief;
use super::review::run_review_with;
use super::review_once::Plan;
use crate::clock::now;
use crate::err::{Error, Res};
use crate::flow;
use crate::json::*;
use crate::qa;
use crate::runner::{sh_code, Guard};
use crate::store::files::artifacts_dir;
use crate::store::repos::{folder_of, git_out};
use crate::store::settings::values::{command_of, ms};
use crate::store::tasks::{one_line, Task};
use crate::task_plan;
use std::path::{Path, PathBuf};

/// The task's last verdict: `{ head, conform, gaps, plan, by, at }`, or `{ head, error, at }` when the QA gave none.
pub const KEY: &str = "qa";
/// A verdict is already there for this very head: it does not run again. One that failed to give one runs again.
fn known(t: &Obj, head: &str) -> bool { !head.is_empty() && t.at(KEY).s("head") == head && !t.at(KEY).b("error") }
/// `Stop`: the world moved on (the task was stopped, removed or taken over). `Go`: the pipeline goes on, whatever it found.
pub enum Qa { Stop, Go }
pub struct Ask<'a> { pub change: &'a Value, pub ch: &'a Obj, pub tree: &'a str, pub text: &'a str }
fn dir(id: &str) -> PathBuf { artifacts_dir(id).join("qa") }
/// What the work is held against, and the words that say where it comes from.
fn plan_of(t: &Task, head: &str, root: &Path) -> Res<(String, String)> {
    if let Some(p) = task_plan::read(t, head)? { return Ok((p, format!("plan : {}", t.at("taskPlan").s("path")))); }
    if t.b("pr") {
        let r = flow::git::gh(&["pr", "view", &flow::git::pr_number(t.s("pr")), "--json", "body"], root, 60000);
        if r.status != 0 { return Err(Error::new(format!("the pull request's description could not be read: {}", r.stderr.trim()))); }
        let body = serde_json::from_str::<Value>(&r.stdout)?.t("body");
        if !body.trim().is_empty() { return Ok((body, "sans --plan : description de la PR".into())); }
    }
    let d = if t.b("description") { format!("{}\n\n{}", t.s("title"), t.s("description")) } else { t.t("title") };
    Ok((d, "sans --plan : description de la tâche".into()))
}
/// A conform verdict of an earlier commit, for this head: the same plan, and since the commit the QA really saw (V, never
/// a head the verdict was carried to) no file of the branch changed (proof_at.rs), as after a merge of main. V, when it
/// holds.
fn held(t: &Task, head: &str, plan: &str, a: &Ask) -> Option<String> {
    let v = t.at(KEY);
    if v.at("conform") != &json!(true) || v.s("head").is_empty() || v.s("planOf") != task_plan::fingerprint(plan) { return None; }
    let lands = a.change.s("range").split("...").next().unwrap_or("");
    if lands == "HEAD" { return None; } // where it started is not known: in doubt, held again
    let seen = if v.s("keptFrom").is_empty() { v.t("head") } else { v.t("keptFrom") };
    crate::proof_at::holds(Path::new(a.tree), &seen, head, lands).ok().map(|_| seen)
}
/// The step gave no verdict: said on the task and on its message, and the pipeline goes on.
fn failed(g: &mut Guard, head: &str, why: &str) -> Res<Qa> {
    g.set(|t| t.put(KEY, json!({ "head": head, "error": one_line(why, 2000), "at": now() })))?;
    Ok(Qa::Go)
}
/// The QA of the commit to land.
pub fn run(id: &str, g: &mut Guard, a: &Ask) -> Res<Qa> {
    let t = g.check()?;
    let head = a.change.t("head");
    if known(&t, &head) { return Ok(Qa::Go); }
    // The plan as it is at this head: as it was when the task was added, but for amendments at its end.
    let (plan, says) = match plan_of(&t, &head, &folder_of(id)) { Ok(p) => p, Err(e) if task_plan::in_branch(&t) => return kept(id, g, &t, &head, obj(json!({})), vec![format!("plan modifié : {}", e.msg)], t.at("taskPlan").s("path"), ""), Err(e) => return failed(g, &head, &e.msg) };
    if t.at("taskPlan").is_object() && !task_plan::intact(&plan, t.at("taskPlan").s("fingerprint")) {
        return kept(id, g, &t, &head, obj(json!({})), vec!["plan modifié : il ne peut changer que par des blocs « Amendement A<n> » ajoutés à la fin".into()], &says, "");
    }
    if let Some(seen) = held(&t, &head, &plan, a) {
        // The repo's own command is no agent: it runs again on the new head, and the verdict is carried only if it passes.
        let cmd = command_of(a.ch.at("qa.command"));
        let (pf, mf) = (dir(id).join("plan.md"), dir(id).join("matrice.md"));
        let passes = if cmd.is_empty() || t.b("proposition") || !qa::has_criteria(&plan) { true } else if !mf.is_file() { false } else {
            std::fs::write(&pf, &plan)?;
            match repo_command(id, g, a, &cmd, &pf, &mf, &head)? { None => return Ok(Qa::Stop), Some((code, _)) => code == Some(0) }
        };
        if passes {
            g.set(|t| { let q = t.obj_mut(KEY); q.put("head", head.as_str()); q.put("keptFrom", seen.as_str()); })?;
            return Ok(Qa::Go);
        }
    }
    let tree = Path::new(a.tree);
    let files = match task_plan::paths_z(tree, &["diff", "--name-only", "--no-renames", "-z", a.change.s("range")]) { Ok(f) => f, Err(e) => return failed(g, &head, &e.msg) };
    let ids = qa::ids(&plan);
    let d = dir(id);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d)?;
    let (plan_file, matrix_file) = (d.join("plan.md"), d.join("matrice.md"));
    std::fs::write(&plan_file, &plan)?;
    let (pf, range, proposition) = (plan_file.clone(), a.change.t("range"), t.b("proposition"));
    let (said, h, sc) = (says.clone(), head.clone(), files.clone());
    let spec = Plan { brief: Box::new(move |t, dir| qa_brief(t, dir, &pf, &said, &h, &range, proposition)), read: Some({ let h = head.clone(); Box::new(move |raw| qa::read(raw, &h, &sc, &ids)) }), risk: None };
    let r = run_review_with(id, g, a.text, Some(a.change), true, a.ch, "", Some(&spec))?;
    if r.aborted { return Ok(Qa::Stop); }
    let Some(v) = r.review else { return failed(g, &head, &r.error) };
    let mut gaps = qa::gaps(&v);
    std::fs::create_dir_all(&d)?;
    std::fs::write(&plan_file, &plan)?;
    std::fs::write(&matrix_file, qa::matrix(&v))?;
    // The repo's own command, on a build whose plan has criteria: 0 conform, 1 a gap, anything else is no verdict.
    let cmd = command_of(a.ch.at("qa.command"));
    let mut out = String::new();
    if gaps.is_empty() && !cmd.is_empty() && !proposition && qa::has_criteria(&plan) {
        let Some((code, o)) = repo_command(id, g, a, &cmd, &plan_file, &matrix_file, &head)? else { return Ok(Qa::Stop) };
        out = o;
        match code { Some(0) => {} Some(1) => gaps.push(format!("qa.command ({cmd}) : {}", out.chars().take(4000).collect::<String>())), c => return failed(g, &head, &format!("qa.command ({cmd}) ended with {}\n{out}", c.map(|c| format!("code {c}")).unwrap_or("no code".into()))) }
    }
    let mut v = v;
    v.put("by", r.by.clone());
    v.put("planOf", task_plan::fingerprint(&plan));
    kept(id, g, &t, &head, v, gaps, &says, &out)
}
/// `qa.command` with the plan and the matrix, in the worktree: its code and what it said; None when it was stopped.
fn repo_command(id: &str, g: &mut Guard, a: &Ask, cmd: &str, plan_file: &Path, matrix_file: &Path, head: &str) -> Res<Option<(Option<i32>, String)>> {
    let tree = Path::new(a.tree);
    g.set(|t| t.put("msg", "Running the QA command"))?;
    let q = |p: &Path| format!("'{}'", p.display().to_string().replace('\'', "'\\''"));
    let env = vec![("HERDR_PROJECTS_ID".to_string(), id.to_string()), ("HERDR_PROJECTS_WORKTREE".into(), a.tree.to_string()), ("HERDR_PROJECTS_REPO".into(), folder_of(id).display().to_string())];
    let alive = || g.check().is_ok();
    let (o, code) = sh_code(&format!("{cmd} {} {}", q(plan_file), q(matrix_file)), tree, &env, ms(a.ch.s("check.timeout")) as f64 / 60000.0, Some(&alive), None, None);
    // What it changed is put back: what merges is what was looked at.
    let read = |args: &[&str]| task_plan::git_read(tree, args).map(|o| String::from_utf8_lossy(&o).trim().to_string()).unwrap_or_default();
    if read(&["rev-parse", "HEAD"]) == head && !read(&["status", "--porcelain"]).is_empty() { let _ = git_out(tree, &["reset", "--hard", head]); let _ = git_out(tree, &["clean", "-fd"]); }
    Ok((!o.aborted).then_some((code, o.out)))
}
/// The verdict, with its head: on the task, in its artifacts, and as a comment on its pull request, all as information.
#[allow(clippy::too_many_arguments)]
fn kept(id: &str, g: &mut Guard, t: &Task, head: &str, v: Obj, gaps: Vec<String>, says: &str, out: &str) -> Res<Qa> {
    let conform = gaps.is_empty();
    let mut all = v.clone();
    for (k, x) in [("head", json!(head)), ("conform", json!(conform)), ("gaps", json!(gaps)), ("plan", json!(says)), ("at", json!(now()))] { all.put(k, x); }
    let d = dir(id);
    std::fs::create_dir_all(&d)?;
    std::fs::write(d.join("verdict.json"), serde_json::to_string_pretty(&all)?)?;
    let mut short = all.clone();
    short.del("elements"); short.del("files");
    if t.b("pr") {
        let mut parts = vec![format!("**QA de fidélité · {}** · `{head}` · pour information, ne bloque ni l'approbation ni la fusion", if conform { "conforme".to_string() } else { format!("{} écart(s)", gaps.len()) }), says.to_string()];
        if !conform { parts.push(gaps.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n")); }
        if v.has("elements") { parts.push(qa::matrix(&v)); }
        let notes = strings(v.at("notes"));
        if !notes.is_empty() { parts.push(format!("Remarques, sans effet sur le verdict :\n{}", notes.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n"))); }
        if !out.is_empty() { parts.push(format!("```\n{}\n```", out.chars().take(4000).collect::<String>())); }
        let body: String = parts.join("\n\n").chars().take(60000).collect(); // GitHub takes 65536
        // Tried three times: without it, the verdict is still on the task, which says the comment could not be posted.
        let post = || flow::git::gh(&["pr", "comment", &flow::git::pr_number(t.s("pr")), "--body", &format!("{body}{}", flow::git::BOARD_COMMENT)], &folder_of(id), 60000);
        let mut r = post();
        for _ in 0..2 { if r.status != 0 { r = post(); } }
        if r.status != 0 { short.put("commentError", one_line(r.stderr.trim(), 600)); }
    }
    g.set(|t| t.put(KEY, Value::Object(short)))?;
    Ok(Qa::Go)
}
/// What the approval message says of the verdict on `head`, as information. Empty when it is conform, or of another head.
pub fn said(t: &Obj, head: &str) -> String {
    let q = t.at(KEY);
    if head.is_empty() || q.s("head") != head { return String::new(); }
    if q.b("error") { return format!("Fidelity QA: no verdict ({}), for information.", one_line(q.s("error"), 200)); }
    let n = q.arr("gaps").len();
    if n == 0 { String::new() } else { format!("Fidelity QA: {n} gap(s), for information.") }
}
