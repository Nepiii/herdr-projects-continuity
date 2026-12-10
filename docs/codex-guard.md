# The guard of the board's folder for Codex

A Codex that works on a task (an agent, a planner, a reviewer, a comparison of attempts) may write in the board's own
folder (`~/.herdr-projects`) only the files its rules give it, as a Claude Code agent may
([how work gets done](how-work-gets-done.md#how-the-board-knows-the-work-is-finished)). A Codex hook sees to it:
`herdr-projects board-guard`, run before each shell command and each patch of Codex's edit tool (`apply_patch`), in
every access (`full`, `ask`, `auto`) and on Linux as on macOS. Reading passes, and so do the board's own commands. A
Codex of yours that works on no task is let alone: the hook reads the task from `HERDR_PROJECTS_ID`.

**Codex runs a hook only once you approved it**, so the board cannot put it there itself: until you do, on each machine,
Codex's rules alone say it.

1. Add it to `~/.codex/hooks.json` (an entry of yours stays):

   ```
   f=~/.codex/hooks.json; [ -s "$f" ] || echo '{}' > "$f"
   jq --arg c "$HOME/.herdr-projects/data/bin/herdr-projects board-guard" '.hooks.PreToolUse += [{matcher: "Bash|apply_patch", hooks: [{type: "command", command: $c, timeout: 10}]}]' "$f" > "$f.new" && mv "$f.new" "$f"
   ```

2. Start `codex` at once and answer its "Hooks need review" dialog: look at the hook, trust it. Until then every Codex the board
   starts waits at that dialog.

A home folder kept elsewhere (`HERDR_PROJECTS_HOME`) changes the path of the command.

In a shell command a patch counts only where `apply_patch` is the program that runs (also behind `env A=1`, `nohup` and
their kin, in a shell it starts, at the end of a pipe), in the folder it runs in (`cd`, `env -C`). Shown, searched for, or read by another program, it is text.

What it does not see, as Claude's: a program or script of the agent's own (`python -c …`), a path known only once the
command runs, what is typed into a program that already runs. And a hook that cannot run (the program is gone, ten
seconds have passed) refuses nothing.
