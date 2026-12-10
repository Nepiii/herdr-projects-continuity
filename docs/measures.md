# Measures

**The board records task endings, stops, weekly quotas and requests for the human** in `measures.jsonl` in its data
folder (`~/.herdr-projects/data/measures.jsonl`, [the home folder](home-folder.md)). One JSON object a line, only ever
added to, written by the board's own code and never by an agent. Each machine has its own file.

```json
{"at":"2026-11-24T18:40:12.000Z","event":"merged","task":"my-app/12","repo":"my-app","spent":600000,"rounds":{"check":1,"review":3},"stops":{"limite-budget":1,"limite-revue":0}}
{"at":"2026-11-24T19:00:00.000Z","event":"quota-hebdomadaire","provider":"Claude","resetsAt":"2026-11-26T21:00:00.000Z","task":"my-app/12"}
```

| `event` | When |
|---|---|
| `merged` | its work was merged |
| `done` | it ended with nothing merged, or you called it done |
| `dropped` | its agent said there was nothing to do (`report --state dropped`), and you or a coordinator ended it (`finish`) |
| `archived`, `cleared` | you archived it, or cleared it away, before it was done |
| `limite-budget`, `limite-revue` | it stopped at `limit.tokens`, or at the review limit |
| `stopped` | you stopped it (`stop`), or it stopped at `limit.time` |
| `quota-hebdomadaire` | a subscription's weekly limit cut off an agent or a reviewer: one line for each reset, at once, with the first task it cut off (also with `board.notify none`) |
| `asked` | a task starts needing the human, for example when it asks a question, needs approval or fails |
| `answered` | a task stops needing the human |
| `installed`, `install-failed` | a release was installed on this machine, or failed and the old program was put back: `version`, `was`, `machine`, and `why` it failed ([releases](releases.md)) |

## Requests for the human

```json
{"event":"asked","request_id":"2ee80f2fa1682115d449b4c1669a1a62","at":"2026-12-02T09:00:00.000Z","task":"my-app/12","repo":"my-app","machine":"vm-yew","stage":"asks","kind":"auth","motif":"acces","family":"acces","question":"Need a GitHub login"}
{"event":"answered","request_id":"2ee80f2fa1682115d449b4c1669a1a62","at":"2026-12-02T09:01:30.000Z","task":"my-app/12","repo":"my-app","machine":"vm-yew","stage":"asks","kind":"auth","motif":"acces","family":"acces","question":"Need a GitHub login","wait_seconds":90,"by":"jean","resolved_by":"jean"}
```

`at` is UTC. `machine` is the hostname of the machine that owns the task. `answered` keeps the original stage,
kind, motif, family and question. The question is one line of at most 200 characters. An implicit wait may have
empty `motif` and `family`. See [blocked-report motifs](waiting-for-you.md#the-motif-of-a-wait) for the families.

`by` (also available as `resolved_by`) is `jean` for Jean's reply, approval or restart. A coordinator acting in
that capacity under `approve.coordinator yes` is recorded as `coordinator`. The task's own agent resuming via
a report is `agent`. The board records `stale` when the wait closes without an attributable answer, including
when someone archives, finishes, stops, clears or drops the task.

An immediate recommendation records `answered` with `by=auto-recommandation`, its motif and zero wait seconds.
It has no corresponding `asked` because the human was never solicited. For a chosen attempt, `attempt_id`
identifies that execution even if a new attempt later uses the same letter.

Count `asked` for the volume of requests and `answered` for their wait times and resolutions. Repeated reports and
observations during the same wait count once. A later wait starts a new pair with a new `request_id`. The board records
a task put under Needs you by a silent coordinator even while the task is still to do. A dropped notice, a third-party
wait and a provider quota pause are excluded when they do not raise a solicitation.

The board saves pending solicitation lines with the task before appending them. If the journal is temporarily
unavailable, the keeper retries at the next pass, including for archived or cleared tasks. A retry preserves the
original timestamps and skips lines already present under the same `request_id` and event.

## Task endings and stops

A task's line:

| Field | Means |
|---|---|
| `task`, `repo` | the task's id and its repo |
| `spent` | its `spent.total`, in tokens ([limits](limits.md)); `null` while it is not counted (no limit set) |
| `rounds` | the automatic rounds that `review.total` counts, by reason (`review`, `check`, `checks`, `pr`, `conflict`, `fallback`, `qa`, `research`), over the whole task, also those from before you started it again; `null` when its count cannot be read |
| `stops` | how often it stopped at each of the two limits, this stop included |

- The numbers are those of the whole task so far. A task stopped and later merged has a line for each: its last line is
  the one to add up. A task that is started again and ends again has another line.
- [An attempt](attempts.md) has no line of its own for its end, only for its stop at `limit.tokens`, under its own id.
- Where the message says no reset the board can read, `resetsAt` is `null` and each cut-off has its line: nothing tells
  whether two of them are the same quota.
- Where the line cannot be written, the task goes on without it.

Where it is: `crates/core/src/store/measures.rs`; tests: `tests/limits/measures.rs`.
