//! A long check output made short for a task's failure detail: the start, the end, and every line that says what
//! failed (`not ok`, `FAIL`, `panicked`, `error[`…) with a few lines around it. The whole output stays in a file of
//! the task, named in the detail.
use super::files::dir_of;
use std::sync::LazyLock;

/// The name of the file, in the task's own folder, that keeps the last failed check's whole output.
pub const FILE: &str = "check-output.txt";
/// What a shortened output may take, so the detail stays under the board's bound for one (failures.rs).
pub const BUDGET: usize = 60000;
const HEAD: usize = 20;
const TAIL: usize = 40;
const LONGEST_LINE: usize = 2000;

/// A line that names a failure: TAP and node (`not ok`, `✖`), cargo (`FAILED`, `panicked at`, `error[E…]:`),
/// pytest (`FAILED`, `E   `, `Traceback`), jest (`FAIL`, `●`).
static STRONG: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^\s*not ok\b|\bFAIL(?:ED|URE|URES)?\b|\bpanicked at\b|^\s*error(?:\[E?\d+\])?:|^\s*✖|^\s*●\s|^E\s{2,}|^Traceback \(most recent call last\)|\bAssertionError\b").unwrap());
/// A line that may say what went wrong, kept when there is room after the strong ones.
static WEAK: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)\bfail(?:ed|s|ure|ures)?\b|\b\w*Error\b|\berror\b|\bexpected\b").unwrap());
/// A line that only counts failures, none of them (`0 failed`, `# fail 0`): no failure to show.
static NONE_FAILED: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)\b0 (?:failed|failures?)\b|^#\s*fail\s+0\s*$").unwrap());

fn clip(l: &str) -> &str { if l.len() <= LONGEST_LINE { return l; } let mut a = LONGEST_LINE; while !l.is_char_boundary(a) { a -= 1; } &l[..a] }

/// `out` as it is when it fits `budget` bytes; else its first and last lines and the failing lines with their
/// neighbours, a line in place of each run left out.
pub fn shorten(out: &str, budget: usize) -> String {
    if out.len() <= budget { return out.to_string(); }
    let lines: Vec<&str> = out.split('\n').map(clip).collect();
    let n = lines.len();
    let mut keep = vec![false; n];
    let mut used = 0usize;
    let cost = |i: usize| lines[i].len() + 1;
    let add = |keep: &mut Vec<bool>, used: &mut usize, from: usize, to: usize, limit: usize| -> bool {
        // and the line that may say a run before it was left out
        let more: usize = (from..to.min(n)).filter(|&i| !keep[i]).map(cost).sum::<usize>() + 40;
        if *used + more > limit { return false; }
        for k in keep.iter_mut().take(to.min(n)).skip(from) { *k = true; }
        *used += more;
        true
    };
    // Room for the lines that say what was left out.
    let limit = budget.saturating_sub(4096);
    for i in 0..HEAD.min(n) { if !add(&mut keep, &mut used, i, i + 1, limit / 4) { break; } }
    for i in (n.saturating_sub(TAIL)..n).rev() { if !add(&mut keep, &mut used, i, i + 1, limit / 2) { break; } }
    let failing = |i: &usize| !NONE_FAILED.is_match(lines[*i]);
    let strong: Vec<usize> = (0..n).filter(|&i| STRONG.is_match(lines[i])).filter(failing).collect();
    let weak: Vec<usize> = (0..n).filter(|&i| !STRONG.is_match(lines[i]) && WEAK.is_match(lines[i])).filter(failing).collect();
    let mut missed = 0;
    for &i in &strong { if !add(&mut keep, &mut used, i.saturating_sub(2), i + 9, limit) && !add(&mut keep, &mut used, i, i + 1, limit) { missed += 1; } }
    for &i in &weak { add(&mut keep, &mut used, i.saturating_sub(1), i + 3, limit); }
    let mut s = format!("… the output has {n} lines; only its start, its end and the lines that say what failed are shown{} …\n", if missed > 0 { format!(" ({missed} more of those are only in the whole output)") } else { String::new() });
    let mut i = 0;
    while i < n {
        if keep[i] { s.push_str(lines[i]); s.push('\n'); i += 1; continue; }
        let from = i;
        while i < n && !keep[i] { i += 1; }
        s.push_str(&format!("… {} lines left out …\n", i - from));
    }
    s.truncate(s.trim_end_matches('\n').len());
    s
}

/// The failure detail of a check: `head` (the command and the folder), then its output. An output too long to keep
/// whole is written to the task's `check-output.txt`, named in the detail, and shortened by `shorten`.
pub fn check_detail(id: &str, head: &str, out: &str) -> String {
    if out.len() <= BUDGET { return format!("{head}\n\n{out}"); }
    let file = dir_of(id).join(FILE);
    let saved = std::fs::create_dir_all(dir_of(id)).and_then(|_| std::fs::write(&file, out));
    let whole = match saved { Ok(()) => format!("Whole output: {}", file.display()), Err(e) => format!("The whole output could not be kept ({e}).") };
    format!("{head}\n{whole}\n\n{}", shorten(out, BUDGET))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_stays_whole() { assert_eq!(shorten("a\nb", 10), "a\nb"); }
    #[test]
    fn keeps_the_one_failure_in_the_middle() {
        let mut out = String::new();
        for i in 1..=3000 { if i == 1500 { out.push_str("not ok 1500 - the broken one\n  ---\n  error: boom\n"); } else { out.push_str(&format!("ok {i} - test number {i} passes fine\n")); } }
        let s = shorten(&out, 20000);
        assert!(s.len() < 20000 && s.contains("not ok 1500 - the broken one") && s.contains("error: boom") && s.contains("ok 1 - ") && s.contains("ok 3000 - "), "{s}");
        assert!(s.contains("lines left out"));
    }
    #[test]
    fn huge_lines_and_many_failures_stay_in_the_budget() {
        let out = format!("{}\n{}", "x".repeat(90000), (0..5000).map(|i| format!("not ok {i} - {}", "y".repeat(50))).collect::<Vec<_>>().join("\n"));
        let s = shorten(&out, 20000);
        assert!(s.len() <= 20000 && s.contains("not ok 0 - ") && s.contains("not ok 4999 - ") && s.contains("more of those are only in the whole output"), "{}", s.len());
    }
}
