//! Every task the command line prints, taken back as printed, is the same task or a refusal, never another one: on
//! three boards (this machine and two VMs whose short names clash, sharing keys and repo/n ids), for every herdr
//! registry of machines read when the command runs and every one read when it prints. Each command runs as typed and
//! with --json, and all it prints (text and every field of its JSON, `msg` included) goes through one function that
//! finds each reference: a `repo/n` or a key, with the machine said before it (`vm-a:web/1`), or by the line it is in
//! (`vm-a: proj/1 is archived`) or the JSON answer it is in (`machine`), or none (this machine's). Each is taken back
//! on its machine's own board, and here by a reading (`details`) and by an action (`tell`). A refusal of a name on
//! several machines names each one once, however it is worded. A refusal that only repeats the words typed names no
//! task of its own.
use crate::common;
use crate::far::{theirs, Far};
use common::*;
use serde_json::{json, Value};
use sw::cli::flags::parse;
use sw::json::*;

const A: &str = "vm-a.groupe-a.test";
const B: &str = "vm-a.groupe-b.test";
/// The VMs' tasks: board, id, its key there, title, archived, description. On A, LOC is web's key; on B, proj's. Here,
/// LOC is proj's, APP web's: every repo is on all three, keyed here, so a key of this machine put on another one's task
/// names another task (vm-a:APP-1 is A's proj/1, not its web/1). Their words name tasks too, as their machine names them: shown as sent, they are no name of this one.
const THEIRS: [(&str, &str, &str, &str, bool, &str); 6] = [
    (A, "proj/1", "APP-1", "A proj one", true, "Waits for LOC-1 there."),
    (A, "web/1", "LOC-1", "A web one: fix HTTP/500 after proj/1, then vm-b: web/1", false, "Run git switch release/2026 first."),
    (B, "proj/1", "LOC-1", "B proj one after LOC-1", false, ""),
    (B, "web/1", "WEB-1", "B web one", false, "vm-a:proj/1 first"),
    (A, "web/2", "LOC-2", "A web two", false, ""),
    (B, "web/2", "WEB-2", "B web two", false, ""),
];
/// A task: its board ("here" or a VM's host) and its id there.
type Task = (String, String);
const HERE: &str = "here";

/// The herdr registries of machines: the two VMs named apart, named alike (in both orders), one alone, B named vm-a,
/// none, B named as this machine's key LOC-1, and B named both LOC-1 and vm-a.
const REGISTRIES: [&str; 8] = ["apart", "alike", "alike-reversed", "a-alone", "b-as-vm-a", "none", "b-as-a-key", "b-twice"];
fn registry(name: &str) -> Value {
    let m = |id: &str, label: &str, host: &str| json!({ "id": id, "label": label, "ssh_target": format!("me@{host}"), "session": "default", "enabled": true });
    let (a, b, b_as_a) = (m("a", "vm-a", A), m("b", "vm-b", B), m("b", "vm-a.groupe-b", B));
    match name {
        "apart" => json!([a, b]), "alike" => json!([m("a", "vm-a.groupe-a", A), b_as_a]), "alike-reversed" => json!([b_as_a, m("a", "vm-a.groupe-a", A)]),
        "a-alone" => json!([a]), "b-as-vm-a" => json!([b_as_a]), "b-as-a-key" => json!([a, m("b", "LOC-1", B)]),
        "b-twice" => json!([m("b", "LOC-1", B), m("b2", "vm-a", B)]), _ => json!([]),
    }
}
fn use_registry(w: &World, name: &str) { std::fs::create_dir_all(&w.fake.dir).unwrap(); std::fs::write(w.fake.dir.join("machines.json"), registry(name).to_string()).unwrap(); }
/// The board each name stands for in a registry: a VM's host. A name two machines share stands for both.
fn boards_named(reg: &str, name: &str) -> Vec<String> {
    registry(reg).as_array().unwrap().iter().filter(|m| sw::remote::short_label(m.s("label")) == name).map(|m| m.s("ssh_target").trim_start_matches("me@").to_string()).collect()
}

/// What a name finds on a board, as that board's own `find` would: its id, its key there, here the real board's.
fn find(board: &str, name: &str) -> Option<String> {
    if board == HERE { return sw::store::tasks::find(name).ok().map(|t| t.t("id")); }
    THEIRS.iter().find(|t| t.0 == board && (t.1 == name || t.2.eq_ignore_ascii_case(name))).map(|t| t.1.to_string())
}
fn by_title(title: &str) -> Option<Task> {
    if let Some(t) = THEIRS.iter().find(|t| t.3 == title) { return Some((t.0.into(), t.1.into())); }
    sw::store::tasks::list(sw::store::tasks::ListOpts { include_archived: true, ..Default::default() }).into_iter().find(|t| t.s("title") == title).map(|t| (HERE.into(), t.t("id")))
}

/// Each VM answers as its board would: its list, for one name or id what each action says, and what it finds of
/// `looked` (asked for by its name there: a task to wait for, or a name read on every machine).
fn teach(far: &Far, name: &str, looked: &str) {
    for host in [A, B] {
        let rid = sw::after::far::split(name).map(|x| x.1).unwrap_or_else(|| name.to_string());
        let found = THEIRS.iter().find(|t| t.0 == host && Some(t.1) == find(host, looked).as_deref());
        far.answers(host, "after", &json!({ "ok": true, "tasks": [match found { Some(t) => json!({ "ref": looked, "found": true, "own": t.1, "id": t.1, "name": t.2, "stand": "open" }), None => json!({ "ref": looked, "found": false, "msg": format!("No task {looked}") }) }] }));
        let t = THEIRS.iter().find(|t| t.0 == host && Some(t.1) == find(host, &rid).as_deref());
        let no = json!({ "ok": false, "msg": format!("No task {rid}") });
        let says = |ok: &str| t.map(|t| if t.4 { json!({ "ok": false, "msg": format!("{} is archived. Restore it before making changes.", t.1) }) } else { json!({ "ok": true, "msg": format!("{}: {ok}", t.1) }) }).unwrap_or(no.clone());
        far.answers(host, "do.tell", &says("told"));
        far.answers(host, "do.archive", &says("archived. ? has undo, and the archive."));
        far.answers(host, "do.delegate", &says("delegated"));
        far.answers(host, "do.details", &t.map(|t| json!({ "ok": true, "details": { "task": { "id": t.1, "title": t.3, "description": t.5 } } })).unwrap_or(no.clone()));
    }
}
fn lists(far: &Far) {
    for host in [A, B] {
        let tasks: Vec<Value> = THEIRS.iter().filter(|t| t.0 == host).map(|t| {
            let mut v = theirs(1);
            v["id"] = json!(t.1); v["key"] = json!(t.2.split('-').next().unwrap()); v["title"] = json!(t.3); v["description"] = json!(t.5);
            if t.4 { v["archivedAt"] = json!(1); }
            v
        }).collect();
        far.tasks(host, "1.2.41", json!(tasks));
    }
}

/// The references a printed part (a line of `list`, one of its JSON objects, an answer, a refusal) holds, each with the
/// machine it is said with (None: this machine's): the one before it, else the one the part starts with (`vm-a: …`,
/// `vm-a:web/1 …`), else the `machine` of its JSON answer. Another machine's words, as it sent them, are its own: left out.
fn references(part: &str) -> Vec<(Option<String>, String)> {
    let token = regex::Regex::new(r"(?:^|[^A-Za-z0-9_.@?/+\-])(?:([A-Za-z0-9_.@?\-]+):)?([a-z][a-z0-9_.+\-]*/[0-9]+[a-e]?|[A-Z][A-Z0-9]*-[0-9]+)\b").unwrap();
    let lead = regex::Regex::new(r"^([^\s:/]+):").unwrap();
    let answer = serde_json::Deserializer::from_str(part).into_iter::<Value>().next().and_then(|v| v.ok());
    let owner = match &answer {
        Some(v) => v.get("machine").and_then(|m| m.as_str()).map(String::from),
        None => lead.captures(part).map(|c| c[1].to_string()).filter(|l| !token.is_match(&format!(" {l}"))),
    };
    // A JSON answer's `machine` names a machine, not a task, even one named as a key reads (LOC-1).
    let mut text = regex::Regex::new(r#""machine": "[^"]*""#).unwrap().replace_all(part, "").to_string();
    for t in THEIRS { for words in [t.3, t.5].into_iter().filter(|w| !w.is_empty()) { text = text.replace(words, ""); } }
    token.captures_iter(&text).map(|c| (c.get(1).map(|m| m.as_str().to_string()).or_else(|| owner.clone()), c[2].to_string())).collect()
}

/// What `on:name` named when the command ran (registry `then`): the task, or None.
fn meant(then: &str, on: &Option<String>, name: &str) -> Option<Task> {
    let Some(on) = on else { return find(HERE, name).map(|id| (HERE.into(), id)) };
    if *on == sw::remote::resolve::me() { return find(HERE, name).map(|id| (HERE.into(), id)); }
    let boards = match boards_named(then, on).as_slice() { [one] => vec![one.clone()], [] => [A, B].iter().filter(|h| on == *h || *on == format!("me@{h}")).map(|h| h.to_string()).collect(), _ => vec![] };
    boards.first().and_then(|b| find(b, name).map(|id| (b.clone(), id)))
}
/// Every task `on:name` reaches now (registry `now`): on each board it names, and here by a reading and by an action.
fn reached(w: &World, far: &Far, now: &str, on: &Option<String>, name: &str) -> Vec<(String, Task)> {
    let typed = on.as_ref().map(|m| format!("{m}:{name}")).unwrap_or_else(|| name.to_string());
    let mut got = vec![];
    if let Some(on) = on {
        let mut boards = boards_named(now, on);
        boards.extend([A, B].iter().filter(|h| on == *h || *on == format!("me@{h}")).map(|h| h.to_string()));
        if *on == sw::remote::resolve::me() { boards.push(HERE.into()); }
        got.extend(boards.into_iter().filter_map(|b| find(&b, name).map(|id| (format!("its board {b}"), (b, id)))));
    }
    use_registry(w, now);
    teach(far, &typed, &typed);
    if let Ok(f) = sw::remote::resolve::resolve(&typed) {
        let host = f.machine.as_ref().map(|m| m.target.trim_start_matches("me@").to_string()).unwrap_or(HERE.into());
        if let Some(id) = find(&host, &f.id) { got.push((format!("details {typed}"), (host, id))); }
    }
    let n = far.asked().len();
    match sw::remote::act::far_command("tell", &["tell".into(), typed.clone(), "again".into()], &Obj::new(), false) {
        Ok(Some(_)) | Err(_) => if let Some((host, _, req)) = far.asked()[n..].iter().rev().find(|x| x.1 == "do").cloned() {
            if let Some(id) = find(&host, req.s("id")) { got.push((format!("tell {typed}"), (host, id))); }
        },
        Ok(None) => if let Some(id) = find(HERE, &typed) { got.push((format!("tell {typed}"), (HERE.into(), id))); },
    }
    got
}

/// The commands tried, each as typed and with --json, and the tasks each is about: those it asked a VM for (else this
/// machine's it names), this machine's named, those of its titles (with what they wait for), every task a name is on
/// (a refusal that names each), or this machine's task delegated to wait for a task named with its machine.
enum About { Asked, Here(&'static str), Titles, Named(&'static str), After(&'static str, &'static str, &'static str) }
const COMMANDS: [(&[&str], About); 12] = [
    (&["list"], About::Titles), (&["details", "LOC-1"], About::Here("proj/1")),
    (&["details", "APP-1"], About::Asked), (&["details", "vm-a:LOC-1"], About::Asked), (&["details", "web/1"], About::Here("web/1")),
    (&["details", "web/2"], About::Named("web/2")),
    (&["tell", "vm-a:proj/1", "hello"], About::Asked), (&["tell", "LOC-2", "hello"], About::Here("proj/2")),
    (&["archive", "vm-a:web/1"], About::Asked), (&["delegate", "vm-a:web/1"], About::Asked),
    (&["delegate", "LOC-3", "--after", "vm-a:web/1"], About::After("proj/3", "vm-a", "web/1")),
    // Its line starts with LOC-1, a machine's name in some registries.
    (&["delegate", "LOC-1", "--after", "vm-a:web/1"], About::After("proj/1", "vm-a", "web/1")),
];

/// One command run with registry `then`: what it prints with each registry of `nows` (read as it prints), the tasks
/// it asked a VM to act on or read, and whether it was refused.
fn printed_with(w: &World, far: &Far, args: &[&str], then: &str, nows: &[&str]) -> (Vec<String>, Vec<Task>, bool) {
    use_registry(w, then);
    lists(far);
    let named = args[1..].first().copied().unwrap_or("");
    let after = args.iter().skip_while(|a| **a != "--after").nth(1).map(|r| sw::after::far::split(r).map(|x| x.1).unwrap_or(r.to_string()));
    teach(far, named, after.as_deref().unwrap_or(named));
    let n = far.asked().len();
    let a = parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let out = sw::cli::tasks::command(args[0], &a).map(|(v, said)| (sw::json::tidy(v), said));
    let asked: Vec<Task> = far.asked()[n..].iter().filter(|x| x.1 == "do").filter_map(|(h, _, r)| find(h, r.s("id")).map(|id| (h.clone(), id))).collect();
    // Printed as the program prints it: a refusal of its own when a name it read means another machine now.
    let texts = nows.iter().map(|now| {
        use_registry(w, now);
        match &out { Ok((v, said)) => sw::cli::printed(args[0], &a, v, said).unwrap_or_else(|e| e.msg), Err(e) => sw::cli::shown(&e.msg) }
    }).collect();
    (texts, asked, out.is_err())
}
fn printed(w: &World, far: &Far, args: &[&str], then: &str, now: &str) -> (String, Vec<Task>, bool) {
    let (mut texts, asked, refused) = printed_with(w, far, args, then, &[now]);
    (texts.remove(0), asked, refused)
}

/// The parts of a `list` (a line, or one JSON object) and the tasks each is about: the one of its title.
fn titled(text: &str) -> Vec<(String, Vec<Task>)> {
    if let Ok(Value::Array(v)) = serde_json::from_str::<Value>(text) {
        return v.iter().map(|o| (serde_json::to_string_pretty(o).unwrap(), by_title(o.s("title")).into_iter().collect())).collect();
    }
    text.lines().map(|l| (l.to_string(), THEIRS.iter().map(|t| t.3).chain(MINE).chain([MAC_WEB]).filter(|t| l.contains(t)).filter_map(by_title).collect())).collect()
}
const MINE: [&str; 4] = ["Mac proj one", "Mac proj two", "Mac proj three", "Mac proj four"];
const MAC_WEB: &str = "Mac web one";

/// This machine (proj keyed LOC: proj/1, proj/2 archived, proj/3, and proj/4 to wait for a VM's task; web keyed APP:
/// web/1) and the two VMs,
/// the machines of herdr's registry.
fn three_boards() -> (World, Far) {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "auto" }), ..Default::default() });
    let far = Far::new(&w.base);
    for (n, title) in MINE.iter().enumerate() { assert_eq!(w.add(title), format!("proj/{}", n + 1)); }
    let web = w.base.join("web");
    std::fs::create_dir_all(&web).unwrap();
    for git in [&["init", "-q", "-b", "main"][..], &["commit", "-q", "--allow-empty", "-m", "init"]] { assert!(std::process::Command::new("git").args(git).current_dir(&web).status().unwrap().success()); }
    assert_eq!(sw::actions::filing::add(&web, MAC_WEB, Default::default()).unwrap().t("id"), "web/1");
    for (repo, key) in [("proj", "LOC"), ("web", "APP")] {
        sw::actions::settings::settings_command("set", &["set".into(), "repo.key".into()], &sw::actions::settings::Where { task: None, repo: Some(repo.into()), automation: None, coord: None }, Some(json!(key))).unwrap();
    }
    sw::store::tasks::set("proj/2", json!({ "archivedAt": 1 })).unwrap();
    (w, far)
}

/// herdr-projects/112, F13: vm-a left the registry between a refusal of tell and its printing, which gave vm-a's
/// proj/1 this machine's key, LOC-1, vm-a's web/1 there. It is refused, with no name of a task in it.
#[test]
fn a_refusal_of_tell_is_refused_when_the_registry_changes_before_it_is_printed() {
    let (w, far) = three_boards();
    let refusal = "proj/1 is archived. Restore it before making changes.";
    assert_eq!(printed(&w, &far, &["tell", "vm-a:proj/1", "hello"], "apart", "apart").0, format!("vm-a: {refusal}"));
    let (text, _, _) = printed(&w, &far, &["tell", "vm-a:proj/1", "hello"], "apart", "none");
    assert!(text.starts_with("The board's machines changed while this ran") && references(&text).is_empty(), "{text}");
    // Two machines named vm-a: refused, never the first one's.
    let (text, asked, refused) = printed(&w, &far, &["tell", "vm-a:proj/1", "hello"], "alike", "alike");
    assert!(refused && asked.is_empty() && text.starts_with("vm-a: 2 machines are named vm-a"), "{text}");
}

/// Reviews of herdr-projects/116: a task waited for on another machine is named by its machine and its id there, never
/// its key there (vm-a:LOC-1 was B's proj/1 once vm-a went to B, or once B was named LOC-1). vm-a given to B before
/// it is printed: refused. Two machines named vm-a: refused, as for an action.
#[test]
fn a_task_waited_for_on_another_machine_is_named_by_its_id_there() {
    let (w, far) = three_boards();
    let fresh = sw::store::tasks::get("proj/3").unwrap();
    let delegate = ["delegate", "LOC-3", "--after", "vm-a:web/1"];
    let (text, _, refused) = printed(&w, &far, &delegate, "a-alone", "a-alone");
    assert_eq!((text.as_str(), refused), ("LOC-3: delegated, it is queued after vm-a:web/1 and starts by itself once that is done", false));
    let json = sw::cli::tasks::command("list", &parse(&["list".into(), "--json".into()])).unwrap().0.to_string();
    assert!(json.contains("queued after vm-a:web/1") && !json.contains("vm-a:LOC-1"), "{json}");
    sw::store::tasks::patch("proj/3", |t| *t = fresh.clone()).unwrap();
    let (text, _, _) = printed(&w, &far, &delegate, "a-alone", "b-twice");
    assert!(text.starts_with("The board's machines changed") && references(&text).is_empty(), "{text}");
    let (text, _, refused) = printed(&w, &far, &delegate, "alike", "alike");
    assert!(refused && text.contains("2 machines are named vm-a"), "{text}");
}

#[test]
fn every_task_printed_and_taken_back_is_the_same_task_or_a_refusal() {
    let (w, far) = three_boards();
    let (mut wrong, mut taken) = (vec![], std::collections::HashMap::new());
    let fresh: Vec<Obj> = ["proj/1", "proj/3", "proj/4"].iter().map(|id| sw::store::tasks::get(id).unwrap()).collect();
    for then in REGISTRIES {
        // proj/4 waits for vm-a's web/1 as vm-a was then, when it can: what it waits for is that task.
        sw::store::tasks::patch("proj/4", |t| *t = fresh[2].clone()).unwrap();
        let waited = printed(&w, &far, &["delegate", "LOC-4", "--after", "vm-a:web/1"], then, then).2.then_some(None).unwrap_or_else(|| meant(then, &Some("vm-a".into()), "web/1"));
        for (args, about) in &COMMANDS { for json in [false, true] {
            for (id, t0) in [("proj/1", &fresh[0]), ("proj/3", &fresh[1])] { sw::store::tasks::patch(id, |t| *t = t0.clone()).unwrap(); }
            let args: Vec<&str> = args.iter().copied().chain(json.then_some("--json")).collect();
            let (texts, asked, refused) = printed_with(&w, &far, &args, then, &REGISTRIES);
            for (now, text) in REGISTRIES.iter().zip(texts) {
                let case = |what: String| format!("{} (registry {then}, printed with {now}): {what}", args.join(" "));
                let parts = match about { About::Titles => titled(&text), _ => vec![(text.clone(), match about {
                    About::Asked if asked.is_empty() => find(HERE, args[1]).map(|id| (HERE.to_string(), id)).into_iter().collect(),
                    About::Asked => asked.clone(),
                    About::Here(id) => vec![(HERE.to_string(), id.to_string())],
                    About::Named(name) => [A, B].iter().filter_map(|h| find(h, name).map(|id| (h.to_string(), id))).collect(),
                    About::After(id, on, name) => std::iter::once((HERE.to_string(), id.to_string())).chain(meant(then, &Some(on.to_string()), name)).collect(),
                    About::Titles => vec![],
                })] };
                // A name on several machines asked: refused, naming each once, however the refusal is worded.
                if let (About::Named(name), true) = (about, then == *now) {
                    let mut each: Vec<Task> = registry(then).as_array().unwrap().iter().map(|m| sw::remote::short_label(m.s("label"))).filter(|l| boards_named(then, l).len() == 1)
                        .filter_map(|l| boards_named(then, &l).pop().and_then(|b| find(&b, name).map(|id| (b, id)))).collect();
                    let mut said: Vec<Task> = references(&text).into_iter().filter(|(on, n)| on.is_some() || n != name).filter_map(|(on, n)| meant(then, &on, &n)).collect();
                    each.sort(); said.sort();
                    if each.len() > 1 && (!refused || said != each) { wrong.push(case(format!("{text:?} names {said:?}, not each of {each:?} once"))); }
                }
                for (part, mut tasks) in parts {
                    if tasks.contains(&(HERE.to_string(), "proj/4".to_string())) { tasks.extend(waited.clone()); }
                    for (on, name) in references(&part) {
                        let typed = on.as_ref().map(|m| format!("{m}:{name}")).unwrap_or_else(|| name.clone());
                        // A refusal that repeats what was typed, having asked no VM for anything, names no task of its own.
                        if refused && asked.is_empty() && args.contains(&typed.as_str()) { continue; }
                        let was = meant(then, &on, &name);
                        let at = case(format!("{typed:?} in {part:?}"));
                        if was.as_ref().is_some_and(|t| !tasks.contains(t)) { wrong.push(format!("{at} named {was:?}, not one of {tasks:?}")); continue; }
                        let key = (now.to_string(), on.clone(), name.clone());
                        if !taken.contains_key(&key) { let r = reached(&w, &far, now, &on, &name); taken.insert(key.clone(), r); }
                        for (how, got) in &taken[&key] {
                            if was.as_ref() != Some(got) { wrong.push(format!("{at} taken back by {how} reaches {got:?}, not {was:?}")); }
                        }
                    }
                }
            }
        } }
    }
    assert!(wrong.is_empty(), "{} references reach another task:\n{}", wrong.len(), wrong.join("\n"));
}
