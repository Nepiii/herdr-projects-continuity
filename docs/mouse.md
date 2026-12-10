# The mouse

The board uses the mouse for four things:

- **The wheel** scrolls the chat when the pointer is over it, and moves the selection anywhere else.
- **A click** on a row selects it: a task, a machine's or a project's row. A click on a heading's caret (`▾` `▸`) folds
  or unfolds it.
- **A button** under the text box does what its key does for the selected row ([buttons](#buttons)).
- **A drag** selects text and copies it when you let go.

Every action is still a key. The keys that scroll the chat without a mouse, `Alt+K` and `Alt+J`, are in
[the keys](keys.md).

## The wheel

- **Over the chat** (its box, whose edge says who you talk to): it scrolls a message that is longer than its
  box, two lines a step, faster when you spin it. It works while you type, and never touches your draft.
- **Anywhere else** it does what `↑` and `↓` do. Over the list it moves the selection one task a step. On the
  whole-task page (`Alt+T`) it scrolls the page, two lines a step, also with a draft in the text box. In the `?` menu it
  moves the pick.
- A question, the first-run screen and a paste on show keep the screen still.

**While the text box holds words**, the wheel over the list only moves the view, never the selection. That is because
who the words go to is locked (the hint line under the box says who: `enter send to HSW-34's agent`), and a turn of the
wheel must not send your answer to another agent. The next key brings the view back to the selected task.

## Clicks

- **A click on a task's row selects it**, like `↑` and `↓`. A click on the selected task, or a double-click, opens
  its [full task page](task-panel.md), ready to read and reply. `Enter` opens the same page.
- **A click on a machine's or a project's row selects it and points the chat at its coordinator**, as `Space` does:
  what you type next goes to it (one that never ran is started by your message, on its own machine). The buttons are
  then its coordinator's; `Talk` goes back to the top row's coordinator, and again to this one. A click on the top row
  (All machines, or the one machine) selects it: its coordinator is the one the chat talks to already.
- **A click on a heading's caret** (`▾` open, `▸` folded) **folds it**, or unfolds it, like `Enter` on it
  ([list headings](list-headings.md)). A status group's heading (`to do`, `done`) has no coordinator: a click anywhere
  on it folds it.
- **Click a shortcut** in the bottom hint line or the `?` menu to run it. Each arrow in a paired shortcut has its own
  target. The confirmation box's answer keys work by click too.
- With words in the box, a click on another row keeps the draft's recipient. The hint line lets you send, add a line,
  or put the draft away.
- **A click on a filter** applies it across the machines shown together ([the board](board.md#the-filter-row)).
- A click anywhere else (the header, the chat, the task panel) does nothing.

## Buttons

The text box's bottom edge holds the buttons of the selected row, each with its key beside it:

```
╰─ Approve ctrl+l ─ Full task enter ─ Talk space ─ Open agent alt+o ──────────╯
```

- **A click runs the same action as the key.** Merge, stop and archive still ask for confirmation where required.
- **Only the keys that act on that row have a button.** A task: `Talk`, `Open agent` (when it has an agent), `Full task`, `Approve` (when the task waits for approval), `Yes` for other actions such as retry,
  and `Start agent` when there is an agent to start, `Stop`, `Archive`, `Settings`; an archived task has no `Talk`, `Open agent` or `Stop` (its stop key removes it for good). A machine's or a project's row (and
  All machines'): its coordinator's `Talk` (not on the top row, whose coordinator the chat talks to already), `Open
  agent`, `Stop`, and `Archive` on a project's row (in the archive it restores it), `Settings` where it has settings. An automation's row: its `Settings`. A status group's heading: none.
- **The mouse runs each button directly.** The shortcut shown beside a button is optional when clicking it.
- **They give way from the right** in a narrow window, and the edge says how many it leaves out (`+2`). When
  approval is available, `Approve` and `Full task` come first and fit together at 60 columns. Click the count to open
  the `?` menu.
- **On the full task page**, the edge offers **Open conversation in Herdr** for tasks with an agent. The edge's buttons
  give way while you type or when a confirmation, the menu, settings, or find has the keyboard.

## Selecting and copying

Drag over text: it is highlighted. Let go: it is copied to the clipboard. A double-click outside task rows selects a word. A click
anywhere clears the highlight.

The board draws this selection itself, the same on every terminal. That is needed because a program that asks for the
mouse gets all of it: Herdr, or a terminal outside Herdr, can no longer select text in the board. The copy goes out as
the terminal's clipboard code (OSC 52), which Herdr passes on with its `copied to clipboard` note. The code is
`crates/board/src/board/run/mouse.rs`.

What this changes for you:

- **Dragging selects and copies as before**, but the board draws the highlight, not Herdr. It selects what is on the
  board's own screen, line by line, box edges included, as Herdr's selection of a pane did.
- **Herdr's own selection settings do not apply in the board's pane.** `copy_on_select = false` (keep the selection
  until `Ctrl+C`) is ignored there: the board always copies when you let go.
- **The terminal's own selection** (the one that crosses Herdr's sidebar and panes) is unchanged. Herdr already holds
  the mouse, so hold the terminal's modifier as anywhere in Herdr: `Shift` and drag in most terminals, `Option` in
  iTerm2, `Fn` in macOS Terminal.
- **Links** (the pull request, the evidence links) are terminal links (OSC 8). Clicking one is the terminal's job
  (`Cmd`+click on a Mac), as before. A plain click on a link reaches the board, which does nothing with it. A task's
  report or pull request also opens with a key, `Ctrl+D` ([research.md](research.md#where-a-report-goes)).
- **The wheel over the list moves the selection**, as it did before: Herdr used to turn the wheel into `↑` and `↓`.
- **Some terminals copy nothing on OSC 52** (macOS Terminal; tmux without `set-clipboard on`). There the highlight shows
  but nothing is copied. Herdr's own copy works the same way, so a terminal that copied from Herdr copies from the
  board. Where neither works, use the terminal's own selection with its modifier.

## Why the board takes the whole mouse

Terminals cannot ask for the wheel alone. Without the mouse, Herdr sends the wheel as `↑` and `↓`, without saying where
the pointer is. The board could not tell a turn over the chat from one over the list.

## In the popup

The board works the same in the popup the board key opens (`board.open`: Herdr's own popup). This was tried for real in
a pane of Herdr 0.9.3 and in the popup, where the wheel arrives with its position as in any pane
([checked on Herdr](checked-on-herdr.md)). Drag-to-copy was not tried in the popup.

How the chat grows and where a message starts: [the board](board.md).
