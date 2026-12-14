//! Every task the command line prints, taken back as printed, is the same task or a refusal, never another one: on
//! three boards (this machine and two VMs whose short names clash, sharing keys and repo/n ids), for every herdr
//! registry of machines read when the command runs and every one read when its words are printed. A reference is a
//! `repo/n` or a key, with the machine said before it (`vm-a:web/1`), or by the line it is in (`vm-a: proj/1 is
//! archived`), or none (this machine's). It is taken back on its machine's own board, and here by a reading
//! (`details`) and by an action (`tell`). A refusal that only repeats the words typed names no task of its own.
use crate::common;
use crate::far::{theirs, Far};
use common::*;
use serde_json::{json, Value};
use sw::cli::flags::parse;
use sw::json::*;

const A: &str = "vm-a.groupe-a.test";
const B: &str = "vm-a.groupe-b.test";
/// The VMs' tasks: board, id, its key there, title, archived. On A, LOC is web's key; on B, proj's. Here, LOC is proj's.
const THEIRS: [(&str, &str, &str, &str, bool); 4] = [
    (A, "proj/1", "APP-1", "A proj one", true), (A, "web/1", "LOC-1", "A web one", false),
    (B, "proj/1", "LOC-1", "B proj one", false), (B, "web/1", "WEB-1", "B web one", false),
];
/// A task: its board ("here" or a VM's host) and its id there.
type Task = (String, String);
const HERE: &str = "here";

/// The herdr registries of machines: the two VMs named apart, named alike (in both orders), one alone, none.
const REGISTRIES: [&str; 6] = ["apart", "alike", "alike-reversed", "a-alone", "b-as-vm-a", "none"];
fn registry(name: &str) -> Value {
    let m = |id: &str, label: &str, host: &str| json!({ "id": id, "label": label, "ssh_target": format!("me@{host}"), "session": "default", "enabled": true });
    let (a, b, b_as_a) = (m("a", "vm-a", A), m("b", "vm-b", B), m("b", "vm-a.groupe-b", B));
    match name {
        "apart" => json!([a, b]), "alike" => json!([m("a", "vm-a.groupe-a", A), b_as_a]), "alike-reversed" => json!([b_as_a, m("a", "vm-a.groupe-a", A)]),
        "a-alone" => json!([a]), "b-as-vm-a" => json!([b_as_a]), _ => json!([]),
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

/// Each VM answers as its board would: its list, and for one name or id what it finds and what each action says.
fn teach(far: &Far, name: &str) {
    for host in [A, B] {
        let rid = sw::after::far::split(name).map(|x| x.1).unwrap_or_else(|| name.to_string());
        let found = find(host, name);
        far.answers(host, "after", &json!({ "ok": true, "tasks": [match &found { Some(id) => json!({ "ref": name, "found": true, "own": id, "id": id }), None => json!({ "ref": name, "found": false, "msg": format!("No task {name}") }) }] }));
        let t = THEIRS.iter().find(|t| t.0 == host && Some(t.1) == find(host, &rid).as_deref());
        let no = json!({ "ok": false, "msg": format!("No task {rid}") });
        let says = |ok: &str| t.map(|t| if t.4 { json!({ "ok": false, "msg": format!("{} is archived. Restore it before making changes.", t.1) }) } else { json!({ "ok": true, "msg": format!("{}: {ok}", t.1) }) }).unwrap_or(no.clone());
        far.answers(host, "do.tell", &says("told"));
        far.answers(host, "do.archive", &says("archived. ? has undo, and the archive."));
        far.answers(host, "do.delegate", &says("delegated"));
        far.answers(host, "do.details", &t.map(|t| json!({ "ok": true, "details": { "task": { "id": t.1, "title": t.3 } } })).unwrap_or(no.clone()));
    }
}
fn lists(far: &Far) {
    for host in [A, B] {
        let tasks: Vec<Value> = THEIRS.iter().filter(|t| t.0 == host).map(|t| {
            let mut v = theirs(1);
            v["id"] = json!(t.1); v["key"] = json!(t.2.split('-').next().unwrap()); v["title"] = json!(t.3);
            if t.4 { v["archivedAt"] = json!(1); }
            v
        }).collect();
        far.tasks(host, "1.2.41", json!(tasks));
    }
}

/// The references a printed text holds, each with the machine it is said with (None: this machine's): the one before
/// it, else the one its line starts with (`vm-a: …`), else the `machine` of the JSON object it is in.
fn references(text: &str) -> Vec<(Option<String>, String)> {
    let token = regex::Regex::new(r"(?:^|[^A-Za-z0-9_.@?/+\-])(?:([A-Za-z0-9_.@?\-]+):)?([a-z][a-z0-9_.+\-]*/[0-9]+[a-e]?|[A-Z][A-Z0-9]*-[0-9]+)\b").unwrap();
    let lead = regex::Regex::new(r"^([^\s:/]+): ").unwrap();
    let mut out = vec![];
    let mut machine: Option<String> = None;
    for line in text.lines() {
        if let Some(m) = regex::Regex::new(r#""machine": "([^"]*)""#).unwrap().captures(line) { machine = Some(m[1].to_string()); }
        if line.trim_start().starts_with('{') || line.trim_start().starts_with('[') { machine = None; }
        let said = lead.captures(line).map(|c| c[1].to_string()).filter(|l| !token.is_match(&format!(" {l}")));
        for c in token.captures_iter(line) {
            let on = c.get(1).map(|m| m.as_str().to_string()).or_else(|| said.clone()).or_else(|| machine.clone());
            out.push((on, c[2].to_string()));
        }
    }
    out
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
    teach(far, &typed);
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

/// The commands tried, and the tasks each is about: those it asked a VM for (else this machine's it names), this
/// machine's named, those of its titles, or every task a name is on (a refusal that names each).
enum About { Asked, Here(&'static str), Titles, Named(&'static str) }
const COMMANDS: [(&[&str], About); 10] = [
    (&["list"], About::Titles), (&["list", "--json"], About::Titles), (&["details", "LOC-1"], About::Here("proj/1")),
    (&["details", "APP-1"], About::Asked), (&["details", "vm-a:LOC-1"], About::Asked), (&["details", "web/1"], About::Named("web/1")),
    (&["tell", "vm-a:proj/1", "hello"], About::Asked), (&["tell", "LOC-2", "hello"], About::Here("proj/2")),
    (&["archive", "vm-a:web/1"], About::Asked), (&["delegate", "vm-a:web/1"], About::Asked),
];

/// The words of one command run with registry `then`, printed as the program prints them with registry `now`.
/// Also: the tasks it asked a VM to act on or read, and whether it was refused.
fn printed(w: &World, far: &Far, args: &[&str], then: &str, now: &str) -> (String, Vec<Task>, bool) {
    use_registry(w, then);
    lists(far);
    teach(far, args[1..].first().copied().unwrap_or(""));
    let n = far.asked().len();
    let a = parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let out = sw::cli::tasks::command(args[0], &a).map(|(v, said)| (sw::json::tidy(v), said));
    let asked: Vec<Task> = far.asked()[n..].iter().filter(|x| x.1 == "do").filter_map(|(h, _, r)| find(h, r.s("id")).map(|id| (h.clone(), id))).collect();
    use_registry(w, now);
    let refused = out.is_err();
    let text = match out { Ok((v, said)) => sw::cli::printed(args[0], &a, &v, &said), Err(e) => sw::cli::shown(&e.msg) };
    (text, asked, refused)
}

/// The tasks a line of `list` (text or one JSON object) is about: the one of its title.
fn titled(text: &str) -> Vec<(String, Vec<Task>)> {
    if let Ok(Value::Array(v)) = serde_json::from_str::<Value>(text) {
        return v.iter().map(|o| (serde_json::to_string_pretty(o).unwrap(), by_title(o.s("title")).into_iter().collect())).collect();
    }
    text.lines().map(|l| (l.to_string(), THEIRS.iter().map(|t| t.3).chain(["Mac proj one", "Mac proj two"]).filter(|t| l.contains(t)).filter_map(by_title).collect())).collect()
}

#[test]
fn every_task_printed_and_taken_back_is_the_same_task_or_a_refusal() {
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": "auto" }), ..Default::default() });
    let far = Far::new(&w.base);
    assert_eq!((w.add("Mac proj one"), w.add("Mac proj two")), ("proj/1".to_string(), "proj/2".to_string()));
    sw::actions::settings::settings_command("set", &["set".into(), "repo.key".into()], &sw::actions::settings::Where { task: None, repo: Some("proj".into()), automation: None, coord: None }, Some(json!("LOC"))).unwrap();
    sw::store::tasks::set("proj/2", json!({ "archivedAt": 1 })).unwrap();
    let mut wrong = vec![];
    for then in REGISTRIES { for now in REGISTRIES { for (args, about) in &COMMANDS {
        let (text, asked, refused) = printed(&w, &far, args, then, now);
        let parts = match about { About::Titles => titled(&text), _ => vec![(text.clone(), match about {
            About::Asked if asked.is_empty() => find(HERE, args[1]).map(|id| (HERE.to_string(), id)).into_iter().collect(),
            About::Asked => asked.clone(),
            About::Here(id) => vec![(HERE.to_string(), id.to_string())],
            About::Named(name) => [A, B].iter().filter_map(|h| find(h, name).map(|id| (h.to_string(), id))).collect(),
            About::Titles => vec![],
        })] };
        for (part, tasks) in parts { for (on, name) in references(&part) {
            let typed = on.as_ref().map(|m| format!("{m}:{name}")).unwrap_or_else(|| name.clone());
            // A refusal that repeats what was typed, having asked no VM for anything, names no task of its own.
            if refused && asked.is_empty() && args.contains(&typed.as_str()) { continue; }
            let was = meant(then, &on, &name);
            let case = format!("{} (registry {then}, printed with {now}): {typed:?} in {part:?}", args.join(" "));
            if was.as_ref().is_some_and(|t| !tasks.contains(t)) { wrong.push(format!("{case} named {was:?}, not one of {tasks:?}")); continue; }
            for (how, got) in reached(&w, &far, now, &on, &name) {
                if was.as_ref() != Some(&got) { wrong.push(format!("{case} taken back by {how} reaches {got:?}, not {was:?}")); }
            }
        } }
    } } }
    assert!(wrong.is_empty(), "{} references reach another task:\n{}", wrong.len(), wrong.join("\n"));
}
