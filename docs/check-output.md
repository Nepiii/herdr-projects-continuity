# A failed check's output

When a task's check fails, the board keeps its output in the task's failure detail: what `herdr-projects details`
shows and what goes back to the agent.

- An output up to about 60 KB is kept whole.
- A longer one is kept whole in the task's own folder, `check-output.txt`, and the detail names that file
  (`Whole output: …`).
- The detail then shows the output's first and last lines and every line that says what failed, with a few lines
  around it: `not ok` (TAP, node), `FAIL`/`FAILED` (jest, cargo, pytest), `panicked at` and `error[E…]:` (Rust),
  `✖`, `●`, `E   ` and `Traceback` (node, jest, pytest), `AssertionError`. Lines that only say `failed`, `Error`
  or `expected` come next, while there is room. Each run of lines left out is one line: `… 812 lines left out …`.
- If even the failing lines do not all fit, the first line of the detail says how many are only in the file.

The names of the failed tests are kept beside it (`tests`), for [a yes over that check](approve-over-check.md).

Any other failure detail over 64 KB is shortened the same way, without the file.
