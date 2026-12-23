//! Which of the messages typed into a coordinator stand in what its program saved. Looked for in the conversation the
//! board knows, then in the others written in its folder since: a program can go on in another one than herdr names (a
//! fork of it, a chat opened in its screen). A coordinator's folder can hold your own chats too: a short text there
//! counts only when herdr saw the coordinator take a turn, or when that conversation is known to be the one it writes.
use super::co::Co;
use super::state::home;
use crate::agents::{adapter, installed::file_for, taken::{find, prompts_since, telling, Part, Prompt}, talk::can_read_talk};
use crate::json::*;
use crate::store::move_home::moved_from;
use std::path::{Path, PathBuf};

/// What the saved conversations say. `held`: for each message typed in, does one hold it (None: nothing to read)?
pub struct Read { pub held: Vec<Option<bool>>, parts: Vec<Part>, wrote: Option<PathBuf> }

/// `turned`: did herdr see a turn since this one went in?
pub fn read(co: &Co, c: &Obj, turned: &dyn Fn(&Value) -> bool) -> Read {
    let (kind, given, dir) = (c.at("run").s("kind"), c.arr("given"), home(co));
    let mut out = Read { held: vec![None; given.len()], parts: vec![], wrote: None };
    let Some(since) = given.iter().map(|g| g.i("since")).min().filter(|_| can_read_talk(kind)) else { return out };
    let mut gone: Vec<Part> = c.arr("taken").iter().map(part).collect();
    let known = file_for(kind, c.so("transcript").map(Path::new), c.s("session"), &dir);
    // A conversation found to be the one its program writes stays that for as long as the program runs.
    let wrote = Some(c.at("wrote")).filter(|w| w.b("file") && w.at("run") == c.at("startedAt")).map(|w| PathBuf::from(w.s("file")));
    let mut look = |file: &Path, sure: bool, out: &mut Read| -> bool {
        let Some(prompts) = prompts_since(kind, file, since) else { return false };
        let had = out.parts.len();
        for whole in [true, false] {
            for (i, g) in given.iter().enumerate() {
                if out.held[i] == Some(true) { continue; }
                if sure { out.held[i] = Some(false); } // another conversation without it tells nothing
                if !(sure || telling(g.s("words")) || turned(g)) { continue; }
                if let Some(p) = one(&prompts, g, whole, &gone) { gone.push(p); out.parts.push(p); out.held[i] = Some(true); }
            }
        }
        out.parts.len() > had
    };
    if let Some(f) = &known { look(f, true, &mut out); }
    if let Some(f) = wrote.as_ref().filter(|f| known.as_ref() != Some(f)) { look(f, true, &mut out); }
    if out.held.iter().all(|h| *h == Some(true)) { return out; }
    for (_, f) in adapter::saved_since(kind, &dir, since, moved_from(&dir).as_deref(), 8) {
        if known.as_ref() == Some(&f) || wrote.as_ref() == Some(&f) { continue; }
        if look(&f, false, &mut out) { out.wrote = Some(f); }
    }
    out
}
fn part(p: &Value) -> Part { Part { at: p.i("at"), n: p.i("n") as usize, from: p.i("from") as usize, to: p.i("to") as usize } }
fn one(prompts: &[Prompt], g: &Value, whole: bool, gone: &[Part]) -> Option<Part> { find(prompts, g.s("words"), g.i("since"), whole, gone) }
impl Read {
    /// Kept in its state (`c`): what each prompt was, so that it is not taken for the next message too, and where it writes.
    pub fn keep(&self, c: &mut Obj) {
        let mut l = c.arr("taken").to_vec();
        l.extend(self.parts.iter().filter(|p| !c.arr("taken").iter().any(|x| part(x) == **p)).map(|p| json!({ "at": p.at, "n": p.n, "from": p.from, "to": p.to })));
        let n = l.len().saturating_sub(40);
        c.put("taken", l.split_off(n));
        if let Some(f) = &self.wrote { let run = c.at("startedAt").clone(); c.put("wrote", json!({ "file": f.display().to_string(), "run": run })); }
    }
}
