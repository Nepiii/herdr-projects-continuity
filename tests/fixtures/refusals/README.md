Refused calls as Claude Code and Codex write them in a saved conversation (tests/turns/refusals.rs), recorded on 2026-11-23,
only the calls and their results kept, ids and folders replaced:

- `claude-2.1.330-a`, `-b`: a wait Claude Code refuses itself before any hook (`Blocked: standalone sleep 300`, with no
  `permissionDecision`), a PreToolUse hook that denies or exits with 2 (`hook:PreToolUse`, the production guard and
  `wait-guard` among them), `deny` rules of the launch settings (`rule:flagSettings`; a Write's has no
  `toolDenialKind`).
- `codex-0.171.0-function`, `-script`: the real program against a mock model, with a PreToolUse hook and an
  exec-policy rule (`forbidden`): a direct call, and a script's (`exec`, where nothing written down proves a
  refusal: an error the script throws itself is written the same).
