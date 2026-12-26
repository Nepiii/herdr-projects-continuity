//! The task's own log (runner.log, in its folder): one line of the board's, with its time, beside what its runners print.
use super::files::dir_of;
use super::tasks::one_line;
use crate::clock::{iso, now};
use std::io::Write;

pub fn note(id: &str, words: &str) {
    let line = one_line(&format!("{} {words}", iso(now())), 2048);
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(dir_of(id).join("runner.log")).and_then(|mut f| writeln!(f, "{line}"));
}
