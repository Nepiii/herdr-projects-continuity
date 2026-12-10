The last lines of saved agent conversations, as test input (`test/retry.test.js`; the fake herdr replays them).

Recorded from real files on 2026-10-12 (Codex 0.160.0, Claude Code 2.1.296, pi 1.1.0), with long text cut, and
signatures, request ids and folder names taken out:

- `codex-at-capacity`: the review of herdr-projects/37 that this was built for. One opening message, one command,
  then `task_complete` with no last message and the error "Selected model is at capacity" (`server_overloaded`).
- `codex-unauthorized`, `codex-model-not-supported`: `task_complete` with a 401 and with a 400 (`other`).
- `pi-socket-closed`, `pi-overloaded`, `pi-gateway-502`, `pi-stream-ended`, `pi-unknown-provider`, `pi-flagged`:
  a message with `stopReason: "error"` and its `errorMessage`.
- `claude-model-not-found`: an `isApiErrorMessage` entry (`model_not_found`, 404).

Not recorded, because none could be found or provoked: the files named `-made` are written by hand in the shape of
a recorded one. `claude-overloaded-made` and `claude-rate-limit-made` have the recorded Claude entry's shape with
the API's documented 529 and 429 texts; the two `-finished-made` files are an ordinary finished turn.
- `claude-review-60k-made`, `claude-review-60k-again-made`, `claude-review-1510-made` (tests/limits_review.rs): a reviewer's
  finished turn that used that many tokens.
- `claude-spent-usage-limit-made`, `codex-counted-made` (tests/limits/budget.rs): an agent that used 60k and ran out of
  its allowance, and the turn of the Codex that took over, with its running total (45k without its cache).
- `codex-helper-running-made`, `claude-helper-running-made`, `claude-helper-back-made` (tests/helpers.rs): a turn that
  ends while a helper it started is still at work, in the shape of the recorded ones (Codex 0.162.1's
  `SubAgentActivity`, Claude Code 2.1's "Async agent launched" result and `<task-notification>`), and the turn its
  helper's answer starts.
- `claude-helper-back-mid-turn-made` (tests/finish_missed.rs): a helper whose answer comes back while the agent's turn
  is still going, in the shape recorded on HSW-218 (Claude Code 2.1.300): its `<task-notification>` is only a
  `queue-operation` and an `attachment` (a queued command taken into the running turn), never a message of its own.
- `claude-sleep-refused-made` (tests/turns/refusals.rs): in one turn, a `sleep 300` refused, then `sleep 30` three times:
  the first passes, the guard refuses the others (30 seconds a turn). The refusals are in the shapes recorded in
  `../refusals/claude-2.1.330-b`.
- `claude-idle-compaction` (tests/turns/ended_late.rs): recorded on 2026-10-24 (Claude Code 2.1.312), summary and file
  names cut: what Claude Code writes when it compacts a session left idle an hour after its turn ended, with no prompt.
- `claude-stop-hook-blocked`, `claude-cross-session-notice` (tests/finish_missed/ready.rs): recorded on 2026-11-10 and
  2026-11-03 (Claude Code 2.1.322 and 2.1.317), text, ids and paths cut, the noise entries Claude Code writes between
  (`api-request`, titles, modes) left out. The agent stops, then its program makes it go on in the same turn: a Stop hook
  that blocks (an `isMeta` user entry "Stop hook feedback", a `hook_blocking_error` attachment, a `stop_hook_summary`),
  or a cross-session notice (a `queue-operation`, then an `isMeta` user entry with `turnOrigin: system`). Each answer is
  followed by another `stop_hook_summary`: the Stop hooks, the board's among them, run at both stops.
- `claude-2.1.322-finished` (tests/finish_missed/ready.rs): recorded on 2026-11-11 (Claude Code 2.1.322), the last 20 entries of
  a finished turn, text, tool inputs and results, ids, account ids and paths cut or made up. 2.1.322 writes entries of its own between
  the messages (`api-request`, `api-request-blob` with a `message` of its own, `last-prompt`, `custom-title`,
  `agent-name`, `mode`, `permission-mode`, `session-owner`, `atis-latch`, `bridge-session`, `cost-state`) and a
  `stop_hook_summary` and `turn_duration` after the answer.
- `claude-2.1.322-weekly-usage-limit` (tests/system_banner.rs): recorded on 2026-11-11 (Claude Code 2.1.322), ids,
  folder and session taken out: the entry a weekly usage limit leaves, `You've hit your weekly limit · resets 10pm
  (Europe/Paris)` (`apiError` `usage_limit_reached`, its `rate_limit_info` with `resetsAt` and `seven_day`).
