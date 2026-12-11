//! A machine is named by the name `herdr-projects machines` gives it, compared whole: for every set of machines, a
//! name reaches the one machine that has it, a name two machines share reaches none and is refused, and a machine is
//! left out only when its name is this machine's own. No short name, DNS part or SSH host stands for another.
use crate::common;
use common::*;
use serde_json::json;
use sw::remote::resolve::{machine_named, others};

#[test]
fn every_name_reaches_its_own_machine_or_is_refused_never_another() {
    let me = sw::remote::check::hostname();
    let sets = [
        "vm-a, vm-a.groupe-b.test", "vm-a.groupe-a.test, vm-a.groupe-b.test", "vm-a, vm-b", "me@vm-a, you@vm-a",
        "mac.groupe-b.test, vm-c", "vm-a, ssh://me@vm-a:2200", "vm-b.x.test, vm-b, vm-c",
    ];
    for set in sets {
        let _w = world_with(Opts { repo: true, settings: json!({ "board.machines": format!("{set}, {me}") }), ..Default::default() });
        let all = sw::remote::machines();
        let asked = others();
        // Left out: only this machine's own name, whole.
        assert_eq!(asked.iter().map(|m| m.label.clone()).collect::<Vec<_>>(), all.iter().filter(|m| m.label != me).map(|m| m.label.clone()).collect::<Vec<_>>(), "{set}");
        let mut names: Vec<String> = all.iter().map(|m| m.label.clone()).collect();
        names.extend(all.iter().map(|m| m.target.clone()));
        names.extend(["vm-a.groupe-b.test", "vm-a.groupe-a", "mac", "VM-A", "vm"].map(String::from));
        for name in names {
            let holders: Vec<_> = asked.iter().filter(|m| m.label == name).collect();
            match (machine_named(&name), holders.as_slice()) {
                (Ok(Some((m, said))), [one]) => assert_eq!((&m, said.as_str()), (*one, name.as_str()), "{set}: {name}"),
                (Ok(None), []) => {}
                (Err(e), [_, _, ..]) => assert!(e.msg.contains(&name), "{set}: {name}: {}", e.msg),
                (got, h) => panic!("{set}: {name} reached {:?}, held by {h:?}", got.map(|g| g.map(|g| g.0.target)).map_err(|e| e.msg)),
            }
        }
    }
}
