//! Properties of the way out of a turn past its cap (agents/way_out.rs), over whole families of shell text: a line
//! continuation hides nothing, text after a here-document is read, what is quoted with `'` is only text, and a
//! filter reads its standard input however it names it.
use super::measured::{at, call, turn_of, S};
use super::measured_way_out::{NO_WAY_OUT, WAYS_OUT};
use proptest::prelude::*;
use proptest::test_runner::{RngAlgorithm, TestRng, TestRunner};
use sw::agents::measured::start;
use sw::json::*;

const BOARD: &str = "/x/bin/herdr-projects";
/// Does this command run past both caps?
fn passes(cmd: &str) -> bool {
    [(811 * S, 811 * S), (0, 1801 * S)].iter().all(|(wait, total)| {
        let mut o = Obj::new();
        o.put("s", turn_of("t1", *wait, *total));
        start(&mut o, &call("PreToolUse", "t1", "a", cmd), at(2000, 0), BOARD).is_none()
    })
}
fn runner(cases: u32) -> TestRunner {
    let config = ProptestConfig { cases, failure_persistence: None, max_shrink_iters: 200, ..ProptestConfig::default() };
    TestRunner::new_with_rng(config, TestRng::from_seed(RngAlgorithm::ChaCha, &[11u8; 32]))
}

/// Bash takes a backslash and a new line out before it reads the line, outside `'…'` and here-documents: put
/// anywhere in a refused command, it changes nothing.
#[test]
fn a_line_continuation_anywhere_in_a_refused_command_still_refuses_it() {
    let more = ["git status >\"$(printf x)\"", "git status 2>\"$(printf x)\"", "git log | tail -f", "git log & git status", "git status && sleep 20", "git log | head -- 123"];
    for base in NO_WAY_OUT.iter().chain(&more).filter(|c| !c.contains('\'') && !c.contains("<<")) {
        let cs: Vec<char> = base.chars().collect();
        for i in 0..=cs.len() {
            let cut: String = cs[..i].iter().chain(['\\', '\n'].iter()).chain(&cs[i..]).collect();
            assert!(!passes(&cut), "{cut:?}");
        }
    }
}

/// Whatever comes after a here-document, its delimiter written in any way, is read: a `sleep 20` after it never
/// passes; a here-document with a plain delimiter passes when its text is only text.
#[test]
fn what_follows_a_here_document_is_read_whatever_its_delimiter() {
    let delim = "[A-Za-z_ '\"-]{1,8}";
    let quote = prop::sample::select(vec!["", "'", "\""]);
    let body = prop::collection::vec("[a-z ;&|()<>#'\"]{0,12}", 0..4);
    runner(400).run(&(delim, quote, body, any::<bool>()), |(d, q, lines, dash)| {
        let op = if dash { "<<-" } else { "<<" };
        let lines: Vec<String> = lines.into_iter().filter(|l| l.trim() != d.trim() && !l.contains(&*d)).collect();
        let doc = format!("git commit -F - {op}{q}{d}{q}\n{}{}{d}", lines.join("\n"), if lines.is_empty() { "" } else { "\n" });
        prop_assert!(!passes(&format!("{doc}\nsleep 20")), "{doc:?} then sleep 20");
        prop_assert!(!passes(&format!("{doc}\nprintf x")), "{doc:?} then printf");
        if d.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            prop_assert!(passes(&doc), "{doc:?}");
        }
        Ok(())
    }).unwrap();
    for cmd in ["git status --short <<'END END'\nx\nEND END\nsleep 20", "git status --short <<'END END'\nx\nEND END\nprintf 'EXTRA_COMMAND_EXECUTED'", "git status >\"$\\\n(printf a; printf SUBSTITUTION_EXECUTED >&2)\""] { assert!(!passes(cmd), "{cmd:?}"); }
}

/// Between `'…'`, Bash runs nothing: any text there, Markdown's backticks and `$(` among it, is a message.
#[test]
fn any_text_quoted_with_single_quotes_is_only_a_message() {
    runner(400).run(&"[^'\\x00]{0,40}", |s| {
        for cmd in [format!("git commit -m '{s}'"), format!("{BOARD} report r/1 --state ready --msg '{s}' 2>&1 | tail -1")] {
            prop_assert!(passes(&cmd), "{cmd:?}");
            prop_assert!(!passes(&format!("{cmd}; sleep 20")), "{cmd:?} then sleep 20");
        }
        Ok(())
    }).unwrap();
    for cmd in ["git commit -m 'Documenter le filtre `tail`'", "/x/bin/herdr-projects report r/1 --msg 'lancé `npm run check` : vert' 2>&1 | tail -1"] { assert!(passes(cmd), "{cmd}"); }
    for cmd in ["git commit -m \"Documenter le filtre `tail`\"", "git commit -m \"$(printf x)\""] { assert!(!passes(cmd), "{cmd}"); }
}

/// `tail` and `head` after a `|` read what they are handed, `-` naming it; a file or a follow never passes.
#[test]
fn a_filter_reads_its_standard_input_however_it_names_it() {
    let counts = prop::sample::select(vec!["", "-n 1 ", "-1 ", "-c +2 ", "--lines=3 ", "-q "]);
    runner(100).run(&(prop::sample::select(vec!["head", "tail"]), counts, any::<bool>()), |(f, c, dash)| {
        let cmd = format!("git log | {f} {c}{}", if dash { "-" } else { "" });
        prop_assert!(passes(cmd.trim_end()), "{cmd:?}");
        for file in ["123", "-- 123", "--fol 123", "-f", "- 123"] { prop_assert!(!passes(&format!("git log | {f} {c}{file}")), "{f} {c}{file}"); }
        Ok(())
    }).unwrap();
    for cmd in WAYS_OUT { assert!(passes(cmd), "{cmd}"); }
}
