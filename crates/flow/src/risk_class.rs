//! The class of risk of a task, as the board reads and keeps it (docs/risk.md): what the class is computed from (git,
//! the plan, verify's output, of an earlier commit while it holds), `risk` on the task, and the wait for your yes.
use crate::clock::now;
use crate::err::Res;
use crate::flow::git::has_origin;
use crate::json::*;
use crate::risk::{class, machine_words, Class, Declaration, Input, Read, FILE};
use crate::runner::Guard;
use crate::store::repos::{folder_of, git_out};
use crate::sync;
use crate::task_plan;
use std::path::{Path, PathBuf};

pub fn risky(t: &Obj) -> bool { t.at("risk").s("class") == "risqué" }
/// Classed ordinary: a class that is missing or reads as anything else counts as risky.
pub fn ordinary(t: &Obj) -> bool { t.at("risk").s("class") == "ordinaire" }
fn why(e: crate::err::Error) -> String { e.msg }
fn commit(root: &Path, name: &str) -> Read<String> { git_out(root, &["rev-parse", "--verify", "--quiet", &format!("{name}^{{commit}}")]).map_err(|_| format!("{name} introuvable")) }
/// A file of the repo at a commit: None when there is none of that name.
fn file_at(root: &Path, commit: &str, path: &str) -> Read<Option<String>> {
    if git_out(root, &["--literal-pathspecs", "ls-tree", "--full-tree", commit, "--", path]).map_err(why)?.is_empty() { return Ok(None); }
    task_plan::at_commit(root, commit, path).map(Some).map_err(why)
}
fn at_home(path: &str) -> PathBuf { match path.strip_prefix("~/") { Some(p) => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(p), None => PathBuf::from(path) } }
fn paths(root: &Path, base: &str, head: &str) -> Read<(Vec<String>, Value)> {
    // A moved file by both its names; a path as it is, never quoted.
    let out = git_out(root, &["diff", "--raw", "--no-abbrev", "-z", "--no-renames", "--ignore-submodules=none", &format!("{base}...{head}")]).map_err(why)?;
    // `:<mode> <mode> <blob> <blob> <status>`, then the path.
    let parts: Vec<&str> = out.split('\0').filter(|p| !p.is_empty()).collect();
    let mut blobs = Obj::new();
    for p in parts.chunks(2) {
        let (how, [path]) = (p[0].split(' ').collect::<Vec<_>>(), &p[1..]) else { return Err("diff d'une forme inattendue".into()) };
        if how.len() != 5 || !how[0].starts_with(':') { return Err("diff d'une forme inattendue".into()); }
        blobs.put(path, format!("{} {}", how[1], how[3]));
    }
    Ok((blobs.keys().cloned().collect(), Value::Object(blobs)))
}
/// origin/main read again at the remote, right before a merge's class. Nothing to read in a repo with no origin.
pub fn reread(t: &Obj) -> Read<()> {
    let root = folder_of(t.s("id"));
    if !has_origin(&root) { return Ok(()); }
    sync::fetch_main(&root, "main").map_err(|e| format!("origin/main n'a pas pu être relu ({})", e.msg.lines().next().unwrap_or("")))
}
struct Seen { input: Input, declaration: Option<Declaration>, proof: String }
/// Everything the class of this task at `head` is computed from.
fn seen(t: &Obj, head: &str, main_read: &Read<()>) -> Seen {
    let root = folder_of(t.s("id"));
    let origin = has_origin(&root);
    // Declared on origin/main, whatever origin's HEAD is; in a repo with no origin, where the task lands: the branch your checkout is on.
    let main = main_read.clone().and_then(|_| commit(&root, &if origin { "refs/remotes/origin/main".to_string() } else { "HEAD".into() }));
    let lands = commit(&root, &if origin && sync::via_remote(&root, t) { format!("refs/remotes/origin/{}", sync::main_branch(&root, t)) } else { "HEAD".into() });
    let declared = main.clone().and_then(|m| file_at(&root, &m, FILE));
    let words = machine_words();
    let declaration = declared.as_ref().ok().and_then(|d| d.as_ref()).and_then(|d| Declaration::of(d, words.as_deref()).ok());
    let registry = match declaration.as_ref().and_then(|d| d.third_parties.clone()) {
        Some(p) => main.and_then(|m| file_at(&root, &m, &p)).and_then(|r| r.ok_or_else(|| format!("registre des tiers absent ({p})"))),
        None => Err("aucun registre des tiers".into()),
    };
    // verify's output for this head, or for an earlier commit of the branch when no file of the branch changed since (proof_at.rs).
    let folder = declaration.as_ref().and_then(|d| d.verify.clone()).map(|d| at_home(&d));
    let at = |c: &str| folder.as_ref().map(|d| d.join(format!("{c}.json")));
    let found = folder.as_ref().and_then(|_| crate::proof_at::newest(&root, head, lands.as_deref().unwrap_or(""), |c| at(c).is_some_and(|p| p.is_file())));
    let proof = match &found { Some((c, Ok(()))) => at(c), _ => at(head) };
    let verify = match (&proof, &found) {
        (None, _) => Err("non déclarée".into()),
        (Some(_), Some((c, Err(why)))) => Err(format!("périmée, prise sur {} ({why})", c.chars().take(7).collect::<String>())),
        (Some(p), _) => std::fs::read_to_string(p).map_err(|_| "absente ou illisible".to_string()).and_then(|s| serde_json::from_str(&s).map_err(|_| "illisible".to_string())),
    };
    let plan = match task_plan::read(t, head) { Ok(Some(p)) => Ok(p), Ok(None) => Err("tâche sans plan (--plan)".into()), Err(e) => Err(format!("plan illisible : {}", e.msg)) };
    let change = lands.and_then(|b| paths(&root, &b, head));
    let blobs = change.as_ref().map(|c| c.1.clone()).unwrap_or(Value::Null);
    let input = Input { blobs, declared, declared_here: file_at(&root, head, FILE), paths: change.map(|c| c.0), proposition: t.b("proposition"), plan, registry, verify, words };
    Seen { input, declaration, proof: proof.map(|p| p.display().to_string()).unwrap_or_default() }
}
/// What of a proposition's change it may not touch, as a check that failed says it; None in a repo with no
/// readable declaration (its class then says so, and it waits for you).
pub fn proposition_red(t: &Obj, head: &str, main_read: &Read<()>) -> Option<String> {
    if !t.b("proposition") { return None; }
    let s = seen(t, head, main_read);
    let d = s.declaration?;
    let out = d.outside(s.input.paths.as_ref().ok()?);
    (!out.is_empty()).then(|| format!("Une proposition ne touche que ses chemins déclarés (@proposition) : {}\nHors de ces chemins :\n{}", if d.proposition.is_empty() { "aucun".into() } else { d.proposition.join(", ") }, out.join("\n")))
}
/// The class at `head`, kept on the task. True: the task waits for your yes, and a merge under way is called off. A yes
/// stands for the criteria it was given to, whole (`of`, a fingerprint): with one more, the task waits for another.
/// No yes covers a main that could not be read (`main_read`).
pub fn waits(g: &mut Guard, head: &str, main_read: &Read<()>) -> Res<bool> {
    let t = g.check()?;
    let s = seen(&t, head, main_read);
    let c: Class = class(&s.input);
    let plan = t.at("taskPlan").t("path");
    let proofs: Vec<String> = [plan, s.proof].into_iter().filter(|p| !p.is_empty()).chain(t.so("pr").map(String::from)).collect();
    let of = |x: &crate::risk::Criterion| task_plan::fingerprint(&json!([x.key, x.text, x.of]).to_string());
    let known = |x: &crate::risk::Criterion| t.at("risk").arr("criteria").iter().any(|k| k.s("of") == of(x));
    let same = c.criteria.iter().all(known);
    let shown = same && main_read.is_ok() && t.at("risk").s("head") == t.s("reviewedHead") && t.at("mergeIntent").is_object() && !t.at("mergeIntent").b("auto");
    let stays = c.risky() && !shown;
    g.set(|t| {
        if stays && !same { t.put("notice", Value::Null); } // told anew, also where it waited already
        t.put("risk", json!({ "class": c.word(), "head": head, "at": now(), "proofs": proofs, "criteria": c.criteria.iter().map(|x| json!({ "key": x.key, "text": x.text, "of": of(x) })).collect::<Vec<_>>() }));
        if c.by_verify() && !t.arr("choix").is_empty() { let mut all = t.arr("choix").to_vec(); for x in all.iter_mut().filter_map(|x| x.as_object_mut()) { x.put("aConfirmer", true); } t.put("choix", all); }
        if stays { t.put("mergeIntent", Value::Null); }
    })?;
    Ok(stays)
}
/// What a risky task that waits says: its criteria, where the proofs are, and the command. "" for an ordinary one.
pub fn words(t: &Obj) -> String {
    if !risky(t) { return String::new(); }
    let said: Vec<String> = t.at("risk").arr("criteria").iter().map(|c| c.t("text")).collect();
    let proofs = strings(t.at("risk").at("proofs"));
    // Its yes is Jean's own (finish/risk_review.rs): how Jean gives it, on the board or in a terminal of Jean's own.
    let id = t.s("id");
    // Its check failed and an earlier yes passed over it: only the same yes is taken again, with its reason, by no key.
    let over = crate::finish::over_check::owed(t);
    let command = if over { crate::finish::over_check::command(id) } else { format!("herdr-projects approve {id}") };
    let key = if over { String::new() } else { format!("{} sur {id} dans le board, ou ", crate::board::keys::key_name("yes")) };
    let how = if crate::finish::risk_review::jeans(t).is_some() { format!("Jean approuve : {key}{command} dans son propre terminal.") } else { command };
    format!("Risqué : {}.{} {} {how}", said.join(" ; "), if proofs.is_empty() { String::new() } else { format!(" Preuves : {}.", proofs.join(", ")) }, crate::finish::risk_review::said(t))
}
