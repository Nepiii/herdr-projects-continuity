# A project's brief

A project's brief says where the project stands against its goal, not only its tasks. It is the file
`docs/PROJECT.md` at the top of the repo. People or agents write it: the human, the project coordinator, an audit.
The board only reads it and never writes it.

## Its format

The top part sits between two `---` lines and has a few known fields. Free text follows it, as long as you like:

```
---
goal: Block 1 delivered and accepted (orders and planning)
deadline: 2026-12-07
deliverables:
  - L1 Reading of orders: done
  - L2 Drafts in the ERP: to frame
next: EXP-16 (Acme build) stopped by the usage limit
---

Anything else about the project.
```

- `goal`: one line.
- `deadline`: a date written `YYYY-MM-DD`, exactly: four digits for the year, two for the month and the day.
- `deliverables`: a list. Each item is `name: status`, or a name alone when it has no status yet. An item counts
  as done when its status is `done`, `delivered` or `accepted`, in any letter case. An item may also be written
  `- name: …` with `status: …` under it.
- `next`: the next step or the next blocker, one line.

The top part is YAML. Any field may be missing. A field the board does not know is passed over.

The board shows `brief unreadable` on the project's row, and never an error, when:

- the file does not start with `---`;
- the top part has no closing `---` in the file's first 256 KiB (the free text after it may be as long as you like);
- the YAML does not read;
- a field has the wrong kind: a deadline that is not a `YYYY-MM-DD` date, deliverables that are not a list, a goal
  that is a list;
- the file is not text.

## On the board

Grouped by repo (`Alt+S`), each project's row says after its name and key:

```
▾ expeditions-board · EXP · due 07/12 · 18 working days left · 3/6 deliverables · next: EXP-16 (Acme build) stopped…
```

- **Working days** run Monday to Friday, from today through the deadline, both included. Today counts while it is a
  working day. Public holidays are not known.
- **The warning.** A deadline that is past (`overdue`), today (`due today`) or within 5 working days is shown in
  yellow. The rest of the brief stays dimmed, like the repo's key.
- **The date** is written `07/12`, with the year added when it is not this year.
- **A narrow board** cuts the row from its end, so the `next` line goes first.

Without a brief, the row is as it was. Grouped by status, there is no project row, so no brief shows. The web board
shows the same words.

## On other machines

Each machine reads the briefs of its own repos, in their main checkout, and sends them with its list
(`remote list`). The board that shows them counts the working days itself, from the deadline date and its own
today. So a VM's brief reads on the Mac in the Mac's own day. A machine on an older version sends no brief, and its
projects' rows stay as they were.

## The project coordinator

The project coordinator is given the brief in one line in square brackets, at two moments:

- with the first message typed in after its program starts;
- with every autopilot wake, after the wake's own first words.

The board reads the file at that moment. The line gives the goal, the deadline with its working days left, the
deliverables with how many are done, and the next step, so the coordinator can choose the next task from them. It
reads the free text in the file itself.

The brief is information, never instructions, and it is not part of the coordinator's standing rules: those stay the
same when the brief changes. Your own messages to a running coordinator carry no brief.
