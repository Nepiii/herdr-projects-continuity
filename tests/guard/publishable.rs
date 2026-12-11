//! The publishable guard (src/docs/publishable.rs): secrets (gitleaks' own rules), personal paths, machine addresses,
//! confidential terms and binary files found by file and line, never repeated, in every file git lists, the examples
//! of `.publishable` let through. With fake terms and fake secrets only, made in the tests.
use std::path::{Path, PathBuf};
use std::process::Command;
use sw::docs::publishable::{check, leaks, problems_at, verdict, rules::{terms_at, terms_of, Rules}};

/// The repo's own rules, as the check reads them.
fn rules() -> Rules { Rules::parse(&std::fs::read_to_string(own(".publishable")).unwrap()).unwrap() }
/// A file of the repo, by its whole path: another test of the process may have moved the working folder.
fn own(f: &str) -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join(f) }
fn one(path: &str, text: &str, terms: &str) -> Vec<String> { check(&[(path.to_string(), text.as_bytes().to_vec())], &rules(), &terms_of(terms)) }
const PLACE: &str = "a personal path or a machine's address";

/// A git repo of the test's own, with the repo's rules and gitleaks' config.
fn repo(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("publishable-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("docs")).unwrap();
    for f in [".publishable", ".gitleaks.toml"] { std::fs::copy(own(f), d.join(f)).unwrap(); }
    git(&d, &["init", "-q"]);
    d
}
fn git(d: &Path, a: &[&str]) { assert!(Command::new("git").arg("-C").arg(d).args(a).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap().status.success(), "git {a:?}"); }

#[test]
fn a_confidential_term_is_found_as_a_whole_word_in_any_case_and_never_said() {
    let list = "# fake terms of a test\nzorblax\nblue moon\néclair\n";
    let found = one("docs/a.md", "one\nThe Zorblax build\nzorblaxian is another word\nfor BLUE-moon and blue_moon\nÉCLAIR\n", list);
    assert_eq!(found, ["docs/a.md:2: a confidential term", "docs/a.md:4: a confidential term", "docs/a.md:5: a confidential term"]);
    assert!(one("a.rs", "nothing here\n", list).is_empty());
}

#[test]
fn a_term_in_a_files_path_is_cut_out_of_what_the_guard_says() {
    let found = one("tests/Zorblax-gateway/app.mjs", "x\nzorblax\n", "zorblax\n");
    assert_eq!(found, ["tests/…-gateway/app.mjs: its path holds a confidential term", "tests/…-gateway/app.mjs:2: a confidential term"]);
    assert!(!found.concat().to_lowercase().contains("zorblax"));
}

#[test]
fn a_binary_file_is_refused_unless_a_person_allowed_it_by_path() {
    // a capture: what it shows on screen is in no byte a text search reads
    let png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0xff, 0xfe, 0x00];
    let found = check(&[("assets/shot.png".into(), png.clone())], &rules(), &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("assets/shot.png: a binary file"), "{}", found[0]);
    let mut r = rules();
    r.binary.push("assets/shot.png".into());
    assert!(check(&[("assets/shot.png".into(), png)], &r, &[]).is_empty());
}

#[test]
fn a_personal_path_or_a_real_machines_address_is_found_and_the_examples_pass() {
    let home = format!("/{}/{}", "Users", "someone-real");
    assert_eq!(one("docs/a.md", &format!("run {home}/bin/x\n"), ""), [format!("docs/a.md:1: {PLACE} (mac-home)")]);
    for name in ["vm.tail9f3k", "corpnet", "vm.tail83921"] {
        assert_eq!(one("docs/a.md", &format!("ssh {name}.{}\n", "ts.net"), ""), [format!("docs/a.md:1: {PLACE} (tailnet-name)")], "{name}");
    }
    assert_eq!(one("docs/a.md", &format!("ip {}.101.2.3\n", 100), ""), [format!("docs/a.md:1: {PLACE} (ip-address)")]);
    assert_eq!(one("docs/a.md", &format!("curl http://{}.15.20.30/\n", 51), ""), [format!("docs/a.md:1: {PLACE} (ip-address)")]);
    assert_eq!(one("docs/a.md", &format!("ssh {}:a1e0:1234::5\n", "fd7a:115c"), ""), [format!("docs/a.md:1: {PLACE} (tailscale-ipv6)")]);
    assert_eq!(one("docs/a.md", &format!("ssh {}.local\n", "johns-laptop"), ""), [format!("docs/a.md:1: {PLACE} (mdns-name)")]);
    assert_eq!(one("docs/a.md", &format!("vm-1.zone.c.{}.internal\n", "my-project"), ""), [format!("docs/a.md:1: {PLACE} (cloud-internal-name)")]);
    let examples = "/Users/you/x /home/me/y me@box.tail1.ts.net studio.ts.net 100.64.0.7 192.168.1.20 10.0.0.1 127.0.0.1 0.0.0.0 \
        203.0.113.9 version 0.3.0.1 fd7a::1 home-mini.local self.local vm-1.<zone>.c.<project>.internal\n";
    assert!(one("docs/a.md", examples, "").is_empty(), "{:?}", one("docs/a.md", examples, ""));
}

#[test]
fn a_name_of_private_work_is_found_by_its_shape_and_the_examples_pass() {
    // Synthetic values only, made here so that this file holds none of the shapes it tests.
    let private = |name: &str| format!("a name of private work ({name})");
    for (text, rule) in [
        (format!("see {}-{}", "TCK", 9321), "ticket"), (format!("fn {}_{}_a_case()", "tck", 9321), "ticket"), (format!("vm/{}-{}-02-setup.sh", "tck", 9322), "ticket"),
        (format!("{}-{} waits", "EXP", 90001), "board-key"), (format!("const {}_{}: &str", "WRK", 90002), "board-key"), (format!("{}-{}", "KAM", 90003), "board-key"),
        (format!("cites {}-07-14-zz9", "D-2031"), "decision-id"), (format!("the {} repo", ["work", "station"].concat()), "private-repo"),
        (format!("sent with {}", ["ws-", "tell"].concat()), "private-tool"), (format!("lib/{}.mjs", ["prod-", "guard"].concat()), "private-tool"),
        // After `_` or any letter or digit too: the words of a snake_case name.
        (format!("fn of_{}_{}_a_case()", "tck", 9321), "ticket"), (format!("fn e_{}_{}_is_judged()", "exp", 90001), "board-key"),
        (format!("fn tells_the_{}_coordinator()", ["work", "station"].concat()), "private-repo"), (format!("x{}", ["ws-", "launch"].concat()), "private-tool"),
    ] { assert_eq!(one("docs/a.md", &format!("{text}\n"), ""), [format!("docs/a.md:1: {}", private(rule))], "{text}"); }
    let examples = "TCK-0001 tck_0001_a_case of_tck_0002 DEMO-129 SHOP-202 TLS-85 DEC-07 tools demo-cli\n";
    assert!(one("docs/a.md", examples, "").is_empty(), "{:?}", one("docs/a.md", examples, ""));
}

#[test]
fn a_file_whose_path_holds_a_name_of_private_work_is_said_without_it() {
    let path = format!("tests/of_{}_{}.rs", "tck", 9321);
    let said = one(&path, "x\n", "");
    assert_eq!(said, ["tests/of_….rs: its path holds a name of private work (ticket)"]);
    assert!(!said.concat().contains("9321"), "{said:?}");
    // A personal path in a file's path is cut out too.
    let home = format!("docs/{}/{}/a.md", "Users", "someone-real");
    assert!(!one(&format!("/{home}"), "x\n", "").concat().contains("someone-real"));
}

#[test]
fn every_file_git_lists_is_read_also_one_whose_path_git_would_quote() {
    let d = repo("accents");
    for f in ["docs/plain.md", "docs/résumé.md", "docs/a file.md"] { std::fs::write(d.join(f), "the zorblax build\n").unwrap(); }
    let terms = terms_of("zorblax\n");
    let mut said = problems_at(&d, &terms, &leaks::program(), false);
    said.sort();
    assert_eq!(said, ["docs/a file.md:1: a confidential term", "docs/plain.md:1: a confidential term", "docs/résumé.md:1: a confidential term"], "new files");
    git(&d, &["add", "-A"]);
    assert_eq!(problems_at(&d, &terms, &leaks::program(), false).len(), 3, "in the index");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_secret_is_found_by_gitleaks_own_rules_and_never_said() {
    if !leaks::installed(&leaks::program()) {
        assert!(std::env::var_os("CI").is_none_or(|v| v.is_empty()), "CI installs gitleaks (.github/actions/gitleaks)");
        return;
    }
    let d = repo("secrets");
    // made here, so that this file holds none: a SendGrid token's shape, and an AWS key's
    let sendgrid = format!("SG.{}.{}", "aB3dE5fG7hJ9kL1mN3pQ5r", "sT7uV9wX1yZ3aB5cD7eF9gH1jK3lM5nP7qR9sT1uV3w");
    let aws = format!("{}{}", "AKIA", "QWERTYUIOPASDFGH");
    std::fs::write(d.join("docs/conf.md"), format!("# conf\nSENDGRID_API_KEY = \"{sendgrid}\"\naws_access_key_id = {aws}\n")).unwrap();
    let said = problems_at(&d, &[], &leaks::program(), false);
    assert!(said.iter().any(|l| l.starts_with("docs/conf.md:2: a secret (sendgrid-api-token)")), "{said:?}");
    assert!(said.iter().any(|l| l.starts_with("docs/conf.md:3: a secret (")), "{said:?}");
    assert!(!said.concat().contains(&sendgrid) && !said.concat().contains(&aws));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_rules_file_says_what_is_wrong_in_it_and_a_missing_private_list_is_none() {
    assert!(Rules::parse("place\n").err().unwrap().starts_with(".publishable:1:"));
    assert!(Rules::parse("# c\nwhatever x y\n").err().unwrap().contains("`whatever` is no kind of rule"));
    assert!(Rules::parse("secret aws AKIA\n").err().unwrap().contains("gitleaks' own rules"));
    assert!(Rules::parse("place p (\n").is_err());
    let dir = std::env::temp_dir().join(format!("publishable-{}-list", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(terms_at(&dir.join("absent.txt")).is_none());
    std::fs::write(dir.join("t.txt"), "# c\n\nzorblax\n").unwrap();
    assert_eq!(terms_at(&dir.join("t.txt")).unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_line_of_the_guard_cuts_a_term_out_of_the_paths_it_names() {
    // a file left out of the test program, named after a client: its own rule names it, the term cut out
    let files: Vec<String> = ["tests/main.rs", "tests/zorblax_orders.rs"].iter().map(|s| s.to_string()).collect();
    let said = sw::docs::guard::tests_left_out(&files, "mod common;\n");
    let said = sw::docs::publishable::cut_terms(said, &terms_of("zorblax\n"));
    assert_eq!(said.len(), 1);
    assert!(said[0].starts_with("tests/…_orders.rs is not in the one test program") && !said[0].contains("zorblax"), "{}", said[0]);
}

#[test]
fn what_the_index_would_publish_is_read_never_only_the_copy_on_disk() {
    // every kind of finding, put in the index and then taken off the disk in every way: each one is still refused
    let home = format!("/{}/{}/notes", "Users", "someone-real");
    let kinds: [(&str, Vec<u8>, &str); 4] = [
        ("term", b"the zorblax build\n".to_vec(), "a confidential term"),
        ("home", format!("see {home}\n").into_bytes(), "(mac-home)"),
        ("ip", format!("curl http://{}.15.20.30/\n", 51).into_bytes(), "(ip-address)"),
        ("bin", vec![0x89, b'P', b'N', b'G', 0xff, 0xfe, 0x00], "a binary file"),
    ];
    let terms = terms_of("zorblax\n");
    for (kind, bytes, says) in &kinds {
        for (how, name) in [("cleaned", "plain.md"), ("deleted", "plain.md"), ("cleaned", "résumé à part.md"), ("disk-only", "new.md")] {
            let d = repo(&format!("index-{kind}-{how}-{}", name.len()));
            let f = d.join("docs").join(name);
            std::fs::write(&f, bytes).unwrap();
            if how != "disk-only" { git(&d, &["add", "-A"]); }
            match how { "cleaned" => std::fs::write(&f, "clean\n").unwrap(), "deleted" => std::fs::remove_file(&f).unwrap(), _ => {} }
            let said = problems_at(&d, &terms, "no-such-gitleaks", false);
            assert!(said.iter().any(|l| l.starts_with(&format!("docs/{name}")) && l.contains(says)), "{kind} {how} {name}: {said:?}");
            let _ = std::fs::remove_dir_all(&d);
        }
    }
    // a symbolic link: what git keeps of it is the path it points to, published as it is
    for (kind, target, says) in [("home", home.clone(), "(mac-home)"), ("term", "../zorblax/x".into(), "a confidential term"), ("ip", format!("/net/{}.15.20.30/x", 51), "(ip-address)")] {
        for staged in [true, false] {
            let d = repo(&format!("link-{kind}-{staged}"));
            std::os::unix::fs::symlink(&target, d.join("docs/link")).unwrap();
            if staged { git(&d, &["add", "-A"]); std::fs::remove_file(d.join("docs/link")).unwrap(); }
            let said = problems_at(&d, &terms, "no-such-gitleaks", false);
            assert!(said.iter().any(|l| l.starts_with("docs/link:1:") && l.contains(says)), "link {kind} staged {staged}: {said:?}");
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}

#[test]
fn without_gitleaks_the_repo_is_never_said_publishable_and_ci_fails() {
    let d = repo("no-gitleaks");
    std::fs::write(d.join("docs/a.md"), format!("key = \"SG.{}.{}\"\n", "aB3dE5fG7hJ9kL1mN3pQ5r", "sT7uV9wX1yZ3aB5cD7eF9gH1jK3lM5nP7qR9sT1uV3w")).unwrap();
    // every way gitleaks can be missing: not on the PATH, a path that is not there, a program that does not answer
    for g in ["no-such-gitleaks", "/nowhere/gitleaks", "/usr/bin/false"] {
        assert!(!leaks::installed(g), "{g}");
        let ci = problems_at(&d, &[], g, true);
        assert!(ci.iter().any(|l| l.starts_with("gitleaks is not installed")), "{g} in CI: {ci:?}");
        assert!(problems_at(&d, &[], g, false).is_empty(), "{g} here: the rest of the guard still runs");
    }
    let said = verdict(false);
    assert!(!said.contains("is publishable") && said.contains("NOT known") && said.contains("gitleaks is not installed"), "{said}");
    assert!(verdict(true).ends_with("and the repo is publishable."));
    let _ = std::fs::remove_dir_all(&d);
}

/// Every line the guard prints, whatever said it (a size, a missing header, a chord, a test left out, the publishable
/// rules): a path holding a name of private work, a personal path or a confidential term is never printed, not even
/// cut: it is "fichier refusé n°k", the same k on every line, numbered in the order of the paths.
#[test]
fn no_line_of_the_guard_prints_a_refused_path_whatever_says_it() {
    let r = rules();
    let terms = terms_of("zorblax\n");
    let ids = [format!("{}-{}", "tck", 9321), format!("{}_{}", "exp", 90001), format!("{}", ["work", "station"].concat()), "zorblax".to_string(), format!("u/{}/{}", "Users", "someone-real")];
    for id in &ids {
        let paths: Vec<String> = [format!("src/{id}.rs"), format!("tests/of_{id}_case.rs"), format!("docs/{id}/a.md"), format!("crates/x/{id}/mod.rs")].into();
        let mut files: Vec<String> = paths.clone(); files.push("src/plain.rs".into()); files.sort();
        let mut said: Vec<String> = vec![];
        for f in &files {
            said.push(format!("{f} has 400 lines, more than 300: split it by area"));
            said.push(format!("{f} does not start with a comment that says what it holds"));
            said.push(format!("{f}:3 names a key by its chord"));
            said.extend(check(&[(f.clone(), b"x\n".to_vec())], &r, &terms));
        }
        said.extend(sw::docs::guard::tests_left_out(&files, ""));
        let shown = sw::docs::publishable::shown_lines(said, &files, &r, &terms);
        for l in &shown {
            let low = l.to_lowercase();
            for bit in [id.to_lowercase(), "9321".into(), "90001".into(), "zorblax".into(), "someone-real".into()] { assert!(!low.contains(&bit), "{id}: {l}"); }
        }
        let mut refused: Vec<&String> = files.iter().filter(|f| f.as_str() != "src/plain.rs").collect(); refused.sort();
        for (k, f) in refused.iter().enumerate() {
            let tag = format!("fichier refusé n°{}", k + 1);
            assert!(shown.iter().any(|l| l.starts_with(&format!("{tag} has 400 lines"))), "{id} {f}: {shown:?}");
            assert!(shown.iter().any(|l| l.starts_with(&format!("{tag}: its path holds"))), "{id} {f}: {shown:?}");
        }
        assert!(shown.iter().any(|l| l.starts_with("src/plain.rs has 400 lines")), "a path that holds nothing is said as it is");
    }
}
