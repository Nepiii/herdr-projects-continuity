//! The class of risk of a task (docs/risk.md): `risqué` or `ordinaire`, with the criteria that made it so, from what the
//! board read for it. It reads no file itself, and asks no model. What is missing or cannot be read makes a task risky.
use crate::json::*;
use std::collections::BTreeSet;

/// The document's two sections, and the tables they hold.
pub mod document;
/// What the repo declares, `.risk-paths`.
pub mod declaration;
pub use declaration::{machine_words, Amounts, Declaration, FILE};
use document::{amounts, amounts_of, section, third_parties, Line, AMOUNTS, THIRD_PARTIES};

/// Something the board read: its text, or why it could not be.
pub type Read<T> = Result<T, String>;
pub struct Input {
    /// `.risk-paths` where the task lands: None when there is none.
    pub declared: Read<Option<String>>,
    /// The same at the task's head.
    pub declared_here: Read<Option<String>>,
    /// The files of the change, a moved one by both its names.
    pub paths: Read<Vec<String>>,
    /// What each of them holds at the head, by path: its blob.
    pub blobs: Value,
    pub proposition: bool,
    pub plan: Read<String>,
    pub registry: Read<String>,
    pub verify: Read<Value>,
    /// The words of a declaration in the older form, from this machine (declaration::machine_words).
    pub words: Option<String>,
}
#[derive(Debug, PartialEq)]
pub struct Criterion {
    pub key: &'static str,
    /// What you are shown.
    pub text: String,
    /// What it says that of, whole: a yes is given to this, and two that read the same are not the same.
    pub of: Value,
}
#[derive(Debug, PartialEq, Default)]
pub struct Class { pub criteria: Vec<Criterion> }
impl Class {
    pub fn risky(&self) -> bool { !self.criteria.is_empty() }
    pub fn word(&self) -> &'static str { if self.risky() { "risqué" } else { "ordinaire" } }
    /// Risky by what `verify` gave: its replay, or its drafts.
    pub fn by_verify(&self) -> bool { self.criteria.iter().any(|c| ["rejeu", "brouillons"].contains(&c.key)) }
    fn add(&mut self, key: &'static str, text: impl Into<String>) { self.about(key, text, Value::Null); }
    fn about(&mut self, key: &'static str, text: impl Into<String>, of: Value) { self.criteria.push(Criterion { key, text: text.into(), of }); }
}
fn all(of: &[String]) -> String { of.join(", ") }

pub fn class(i: &Input) -> Class {
    let mut c = Class::default();
    let paths = match &i.paths { Ok(p) => p, Err(e) => { c.add("diff", format!("diff illisible : {e}")); return c; } };
    let held = |of: &[String]| json!(of.iter().map(|p| json!([p, i.blobs.at(p)])).collect::<Vec<_>>());
    let declared = match &i.declared {
        Err(e) => { c.about("declaration", format!("déclaration de risque illisible : {e}"), held(paths)); return c; }
        // A repo's first declaration, alone in its change, waits for nobody.
        Ok(None) if paths.len() == 1 && paths[0] == FILE && matches!(&i.declared_here, Ok(Some(t)) if Declaration::of(t, i.words.as_deref()).is_ok()) => return c,
        Ok(None) => { c.about("declaration", format!("dépôt sans déclaration de risque ({FILE})"), held(paths)); return c; }
        Ok(Some(text)) => match Declaration::of(text, i.words.as_deref()) { Ok(d) => d, Err(e) => { c.about("declaration", format!("déclaration de risque illisible : {e}"), held(paths)); return c; } },
    };
    if i.proposition {
        let out = declared.outside(paths);
        if !out.is_empty() { c.about("proposition", format!("hors des chemins de proposition : {}", all(&out)), json!(out)); }
        return c;
    }
    if paths.iter().any(|p| p == FILE) { c.about("declaration", format!("le diff touche la déclaration de risque ({FILE})"), held(&[FILE.to_string()])); }
    let touched: Vec<String> = paths.iter().filter(|p| *p != FILE && declared.risky(p)).cloned().collect();
    if !touched.is_empty() { c.about("chemin", format!("chemins déclarés touchés : {}", all(&touched)), held(&touched)); }
    let verify = match (&declared.verify, &i.verify) {
        (None, _) => None,
        (Some(_), Err(e)) => { c.add("verify", format!("sortie de verify : {e}")); None }
        (Some(_), Ok(v)) => Some(v),
    };
    if let Some(a) = &declared.amounts { by_amounts(&mut c, a, &i.plan, verify); }
    if let Some(v) = verify { for e in &declared.empty { by_empty(&mut c, &e.list, &e.words, v); } }
    if let Some(drafts) = &declared.drafts { by_third_parties(&mut c, &i.plan, &i.registry, verify, drafts); }
    c
}
/// The list of one kind in verify's output: absent is not "nothing changes".
fn list<'a>(c: &mut Class, v: &'a Value, key: &str) -> Option<&'a Vec<Value>> {
    let l = v.get(key).and_then(|x| x.as_array());
    if l.is_none() { c.add("verify", format!("sortie de verify : rubrique {key} absente ou illisible")); }
    l
}
fn by_amounts(c: &mut Class, a: &Amounts, plan: &Read<String>, verify: Option<&Value>) {
    let listed = plan.clone().and_then(|p| section(&p, AMOUNTS).and_then(|s| amounts(&s, &a.keys)));
    match &listed {
        Err(e) => c.about("montants", e.clone(), json!(plan)),
        Ok(l) if !l.is_empty() => c.about("montants", format!("montants du plan : {}", all(&l.iter().map(|x| x.join(" · ")).collect::<Vec<_>>())), json!(l)),
        Ok(_) => {}
    }
    let Some(v) = verify else { return };
    if let Some(replayed) = list(c, v, &a.list) {
        match (amounts_of(replayed, &a.keys), &listed) {
            (Err(e), _) => c.add("verify", e),
            (Ok(r), Ok(l)) => {
                let said: Vec<String> = difference(&r, l).iter().map(|x| format!("au rejeu seulement {x}")).chain(difference(l, &r).iter().map(|x| format!("au plan seulement {x}"))).collect();
                if !said.is_empty() { c.about("rejeu", format!("écart entre le rejeu et la liste du plan : {}", all(&said)), json!([replayed, l])); }
            }
            (Ok(_), Err(_)) => {} // nothing to compare with: said already
        }
    }
}
/// A list of verify's output that must be empty (`@vide`): each of its items is said with the declaration's words.
fn by_empty(c: &mut Class, key: &str, words: &str, v: &Value) {
    if let Some(l) = list(c, v, key) {
        let names: Vec<String> = l.iter().map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).collect();
        if !names.is_empty() { c.about("rejeu", format!("{words} : {}", all(&names)), json!(l)); }
    }
}
/// The rows of `a` that `b` lacks, each as often as it is there more.
fn difference(a: &[Line], b: &[Line]) -> Vec<String> {
    let mut left = b.to_vec();
    a.iter().filter(|x| match left.iter().position(|y| y == *x) { Some(n) => { left.remove(n); false } None => true }).map(|x| x.join(" · ")).collect()
}
fn by_third_parties(c: &mut Class, plan: &Read<String>, registry: &Read<String>, verify: Option<&Value>, key: &str) {
    let table = plan.clone().and_then(|p| section(&p, THIRD_PARTIES).and_then(|s| third_parties(&s)));
    match (table, registry.clone().and_then(|r| document::registry(&r))) {
        (Err(e), _) | (_, Err(e)) => c.about("tiers", e, json!([plan, registry])),
        (Ok(now), Ok(before)) => {
            let flows: BTreeSet<&String> = now.iter().map(|l| &l[0]).collect();
            let before: Vec<Line> = before.into_iter().filter(|l| flows.contains(&l[0])).collect();
            let said: Vec<String> = difference(&now, &before).iter().map(|x| format!("ajouté {x}")).chain(difference(&before, &now).iter().map(|x| format!("retiré {x}"))).collect();
            if !said.is_empty() { c.about("tiers", format!("« {THIRD_PARTIES} » change : {}", all(&said)), json!([now, before])); }
        }
    }
    let Some(v) = verify else { return };
    if let Some(drafts) = list(c, v, key) {
        // A draft with no object or no verdict in words proves nothing.
        let bad: Vec<String> = drafts.iter().filter(|d| d.s("objet").trim().is_empty() || d.s("verdict").trim().is_empty()).map(|d| d.to_string()).collect();
        if !bad.is_empty() { c.about("verify", format!("sortie de verify : brouillon illisible {}", all(&bad)), json!(drafts)); return; }
        let off: Vec<String> = drafts.iter().filter(|d| d.s("verdict") != "conforme").map(|d| d.t("objet")).collect();
        if !off.is_empty() { c.about("brouillons", format!("brouillons en écart avec la table : {}", all(&off)), json!(drafts)); }
    }
}
