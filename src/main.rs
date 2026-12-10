//! The one program: `herdr-projects` and its subcommands. Argument routing only: everything lives in the library.
fn main() {
    // Run by an agent's hook before each of its shell commands: nothing else first, it must be quick and quiet.
    if std::env::args().nth(1).as_deref() == Some("wait-guard") { std::process::exit(sw::agents::wait_guard::hook_main()); }
    if std::env::args().nth(1).as_deref() == Some("coordinator-guard") { std::process::exit(sw::coordinator::ask_guard::hook_main()); }
    if std::env::args().nth(1).as_deref() == Some("board-guard") { std::process::exit(sw::delegate::codex_guard::hook_main()); }
    sw::temp::leave_task_env(); // a command a task's agent ran is the board's, not that task's (temp.rs)
    std::process::exit(sw::cli::main(std::env::args().skip(1).collect()));
}
