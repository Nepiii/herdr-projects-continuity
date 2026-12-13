//! A machine is named by the name `herdr-projects machines` gives it, compared whole: for every set of machines, a
//! name reaches the one machine that has it. A name two machines share, or another machine's that is this machine's
//! own, is a clash: refused, never this machine's, and that machine is never asked. No short name, DNS part or SSH host
//! stands for another.
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;
use sw::remote::resolve::{machine_named, others};

#[test]
fn every_name_reaches_its_own_machine_or_is_refused_never_another() {
    let me = sw::remote::check::hostname();
    let sets = [
        "vm-a, vm-a.groupe-b.test", "vm-a.groupe-a.test, vm-a.groupe-b.test", "vm-a, vm-b", "me@vm-a, you@vm-a",
        "mac.groupe-b.test, vm-c", "vm-a, ssh://me@vm-a:2200", "vm-b.x.test, vm-b, vm-c", "@ME@, vm-a", "@ME@.lan, vm-b",
    ];
    for set in sets {
        let _w = world_with(Opts { repo: true, settings: json!({ "board.machines": set.replace("@ME@", &me) }), ..Default::default() });
        let all = sw::remote::machines();
        let asked = others();
        let holders = |name: &str| all.iter().filter(|m| m.label == name).count() + usize::from(name == me);
        // Asked: every machine whose name is its own alone.
        assert_eq!(asked.iter().map(|m| m.label.clone()).collect::<Vec<_>>(), all.iter().filter(|m| holders(&m.label) == 1).map(|m| m.label.clone()).collect::<Vec<_>>(), "{set}");
        if holders(&me) > 1 { assert!(sw::remote::resolve::resolve(&format!("{me}:proj/1"), true).is_err(), "{set}: a clash is never this machine"); }
        let mut names: Vec<String> = all.iter().map(|m| m.label.clone()).collect();
        names.extend(all.iter().map(|m| m.target.clone()));
        names.extend(["vm-a.groupe-b.test", "vm-a.groupe-a", "mac", "VM-A", "vm"].map(String::from));
        names.push(me.clone());
        for name in names {
            let theirs: Vec<_> = all.iter().filter(|m| m.label == name).collect();
            match (machine_named(&name), holders(&name), theirs.as_slice()) {
                (Ok(Some((m, said))), 1, [one]) => assert_eq!((&m, said.as_str()), (*one, name.as_str()), "{set}: {name}"),
                (Ok(None), 0, []) | (Ok(None), 1, []) => {}
                (Err(e), n, _) if n > 1 => assert!(e.msg.contains(&name), "{set}: {name}: {}", e.msg),
                (got, n, h) => panic!("{set}: {name} reached {:?}, held by {n}: {h:?}", got.map(|g| g.map(|g| g.0.target)).map_err(|e| e.msg)),
            }
        }
    }
}

#[test]
fn a_clash_is_said_by_machines_named_by_readings_and_its_name_refused() {
    let me = sw::remote::check::hostname();
    let w = world_with(Opts { repo: true, settings: json!({ "board.machines": format!("{me}, vm-a, vm-a.groupe-b.test, vm-c") }), ..Default::default() });
    let far = crate::far::Far::new(&w.base);
    far.tasks("vm-c", "1.2.41", json!([]));
    far.answers("vm-c", "after", &json!({ "ok": true, "tasks": [{ "ref": "WEB-9", "found": false }] }));
    let id = w.add("Mine");
    let said = sw::remote::check::say(&sw::remote::check::check(1000));
    assert!(far.asked().iter().all(|x| x.0 == "vm-c"), "machines asks no machine whose name clashes: {:?}", far.asked());
    assert!(said.contains("Names that clash") && said.contains("2 machines are named vm-a") && said.contains(&format!("its name {me} is this machine's too")), "{said}");
    // `machines` checks every machine it knows; the command line asks none that clashes.
    let n = far.asked().len();
    let (v, text) = super::every_machine::run(&["list"]).unwrap();
    assert!(text.contains("vm-a was not asked: 2 machines are named vm-a") && text.contains(&format!("{me} was not asked: its name {me} is this machine's too")), "{text}");
    assert!(v.as_array().unwrap().iter().any(|t| t.s("machine") == "vm-a" && t.b("unreachable")), "{v}");
    let e = super::every_machine::run(&["details", "WEB-9"]).unwrap_err();
    assert!(e.contains("vm-a was not asked") && e.contains(&format!("{me} was not asked")), "{e}");
    // A name in a clash is refused, this machine's own included: never taken for this machine's task.
    assert!(super::every_machine::run(&["details", &format!("{me}:{id}")]).unwrap_err().contains("is this machine's too"));
    assert!(super::every_machine::run(&["archive", "vm-a:proj/1"]).unwrap_err().contains("2 machines are named vm-a"));
    assert_eq!(task(&id).at("archivedAt"), &serde_json::Value::Null);
    assert!(far.asked()[n..].iter().all(|x| x.0 == "vm-c"), "{:?}", far.asked());
}
