# Other machines

**Every machine keeps its own tasks, and the terminal board shows them together.** The local list appears at
once. As soon as Herdr lists other machines, the board asks each one for its tasks independently and adds them
as they arrive. The filter row says `All machines`. A failed discovery leaves the known machines in view while the
board keeps checking. Actions on a remote task run on its machine over SSH. A draft saved in an old
single-machine terminal view is put away for that machine's coordinator. For an older parked draft with no
saved recipient, choose a task or coordinator with Talk, then use Undo.

On the web board the first item of the filter row opens the board picker ([the web UI](web-ui.md)).

## Set up another machine

Machines are found through Herdr only: the ones you added with `herdr machine add`, or the ones you name in
`board.machines`. There is no Tailscale discovery. They are listed in the order of Herdr's machines sidebar
([machine order](machine-order.md)).

When Herdr lists only the local machine, the terminal shows its tasks and continues checking for other machines.

Each other machine needs, once:

```sh
# git, gh, the agent programs it will run, then:
git clone https://github.com/Nepiii/herdr-projects-continuity && cd herdr-projects-continuity
herdr plugin link "$PWD"
sh bin/run.sh install             # gets the program and writes its launcher
```

…and `herdr-projects` on the PATH of a login shell there (next section). How the program is fetched and updated is in
[installing](install.md).

Why SSH: the plugin's commands on another machine travel over the plugin's own SSH connection, because Herdr has no
command that runs a plugin's commands there.

### `herdr-projects` must be on a login shell's PATH

The board asks another machine with `$SHELL -lc 'herdr-projects remote list'`: a login shell that nobody types into, not
an interactive one. A PATH set only for interactive shells does not count. On many systems `~/.bashrc` stops at its "if
not running interactively, return" line, so a PATH set below that line is not found.

Fix it either way:

- set the PATH in the profile file: `~/.profile` or `~/.bash_profile` for bash, `~/.zprofile` for zsh,
  `~/.config/fish/config.fish` for fish (outside its `if status is-interactive` block);
- or link the launcher into a folder a login shell already has:
  `ln -s ~/.herdr-projects/data/bin/herdr-projects ~/.local/bin/`.

Any login shell does, fish too: the board hands it only words every shell reads alike, and lets `/bin/sh` start it
with the command.

Test it from the machine the board is on. All is well when it ends with a line of JSON:

```sh
ssh <machine> 'exec $SHELL -lc "herdr-projects remote list"' | tail -c 200
```

Anything a shell's start-up files print around that line (a banner, a goodbye, anything on stderr) does no harm, however
much and even if it is JSON itself: the board reads the last line that is its own answer.

## Check every machine: `herdr-projects machines`

It lists this machine and each other one: whether it answers, its plugin version and how many tasks it has, or the
reason and what to do. It reads the answers with the same code as the board.

```
vm-home  this machine: a login shell (/bin/bash) finds herdr-projects 0.2.0
vm-a     answers · herdr-projects 0.2.0 · 136 tasks  (exedev@vm-a)
vm-b     does not answer: herdr-projects is not found there  (exedev@vm-b)
    A login shell on vm-b does not find `herdr-projects`.
    …
```

Under each other machine it also says since when it does not answer (and when it last did), and its last outages
with how long each lasted:

```
vm-a     answers · herdr-projects 0.2.0 · 136 tasks  (exedev@vm-a)
    last outages: 10/12 22:14 → 10/12 23:02 (48m), 09:12 → 09:40 (28m)
```

These are noted in `machine-outages.json` in the board's data folder, each time a board or this command asks a machine:
an outage starts at the first ask that failed and ends at the first that answered. While nothing asks (no board open),
nothing is noted, so an outage only covers what was seen. The last ten of each machine are kept.

For this machine it runs the same login shell with a bare environment (the account, its shell and a short PATH, which is
what SSH gives). So you can see on the machine itself whether another one could ask it. `--json` gives the same as data.

## When a machine does not answer

It is never shown as a machine with no tasks.

**A machine that answered before keeps its tasks on the board**, on the terminal and the web board: each stays where it
was (a question, a task that needs you, one ready to approve or one that failed stays under its group), and says when
its machine last sent it, before anything else it says: `last seen 14:32`. One line above the list says since when the
machine is silent and why:

```
vm-a does not answer since 14:35 (cannot connect (it refused the connection)): its tasks as last seen at 14:32.
```

The board keeps the last list each machine sent in its data folder (`machines/<label>.json`, written at most once a
minute): a board opened while a machine is silent shows that list. When the machine answers again, the marks go.

**A machine never read** (or with no list kept) has, where its tasks would be, one line with the reason:

```
vm-a: herdr-projects is not found there.
```

- The terminal shows one grey line per machine that failed, and keeps the other machines' tasks in the list.
- For the full error and next steps, run `herdr-projects machines` or open "Why, and what to do" on the web board.
- The line stays put while the board asks again every half minute. It is never repeated as a message.
- An action on a task of a machine that stopped answering says why, in its one message.

| The line says | What happened | What to do |
|---|---|---|
| cannot connect (its name is not known, connecting timed out, it refused the connection, there is no way to it from here), ssh could not connect | SSH never reached the machine | is it on and on the network? Check its name and port in `herdr machine list` or `board.machines` |
| its host key changed | the machine shows another key than the board saved for it | if it was set up again: `ssh-keygen -R <host> -f ~/.herdr-projects/data/known_hosts` (the board keeps its own list; with a port other than 22 the name is `'[<host>]:<port>'`, and the board's line gives it that way) |
| it does not let the board in | no key that works, or it asks for a password: the board runs SSH in batch mode and cannot type one | `ssh-copy-id <machine>`, or load your key into the SSH agent the board runs under |
| herdr-projects is not found there, node is not found there, its node is too old | a login shell there does not find the program (exit 127), or finds an older Node-based version of it, with no Node there or one older than 22 | fix the login shell's PATH, as above; this version needs no Node |
| it answered something else than the board's answer, it answered nothing, it answered with an error, it answered, but not with its tasks | the command ran but did not print the board's list: an older plugin, a start-up file that prints and stops, an error | update herdr-projects there; run the test above to see all of it |
| it took too long | no answer within 20 seconds | the board asks again by itself; look for a start-up file that waits for something |

## What you see of another machine

- **Headings.** With every machine shown, each machine is a heading of its own, with its repos (or status groups) under
  it. A row has its plain tag (`#1`); the heading above names its machine ([list headings](list-headings.md)).
- **Automations.** A machine's [automations](automations.md) come with its tasks and stand in its part of the list, as
  its tasks do: a group of their own after its tasks' (by repo: under their repo), folding with its heading. Turning them
  on and off, firing, removing and changing their settings all happen on the machine that has them.
- **The chat.** For each task someone is on, its machine sends the last few things said in the conversation: its
  agent's, or its reviewer's during a review, read there from the program's saved conversation. The chat and task panel
  show them like this machine's own, under the same lines that name who said them ([the board](board.md)).
- **Its Coordinator.** While the board shows one other machine by itself, what you type goes to that machine's
  Coordinator, and the chat shows that Coordinator's conversation. The machine sends where its Coordinator stands
  (`idle`, `working`, how many of your messages wait) and the last dozen things said. The box shows them as this machine's:
  your words bright, its answers grey, no labels, and scrolls back through them. A machine with no Coordinator says so (what you type
  there is added as a task).
- **A machine on an older plugin** is recognised by its missing version: its new fields stay blank and the board says
  "update herdr-projects on <machine>". It sends no chat: its agent's last message still shows, and for a reviewer or
  its Coordinator the box says the machine needs the update.

## Every machine from the command line

A machine is named on the command line as `herdr-projects machines` names it (`VM`, `VM-comms`), and this machine by
its own name. The name is compared whole: a short name or a part of a host name stands for no machine.

`herdr-projects list` (with `--query TEXT`, `--archived` or `--all`) holds the tasks of every other machine that
answers, after this machine's own. Every line starts with its machine, this machine's too, even when it is the only
one: `Mac:WEB-1`, `VM:web/108`. Another machine's task is named by its machine and its id there, taken from what that
machine sent. Its title and words are shown as it sent them. With `--json`, `machine` names the machine and another
machine's task has the `id` `VM:web/108`. `--here` keeps to this machine and asks no one.

`details` and `show` read a task on any machine. They take a key (`WEB-108`), an id (`web/108`) or an attempt's id
(`web/108b`), any of those after its machine (`VM:WEB-108`). A name alone that this machine has is this machine's task,
and no other machine is asked. Otherwise the one other machine that has it is read. When several have it, the reading
is refused and names each one (`VM:web/108, VM-comms:web/108`). The answer is that machine's: its `machine` is added,
and its task's `id` is said with its machine. The actions (`tell`, `approve`, `archive`…) work as before: another
machine's task is named with its machine first.

A machine that does not answer is named on a line of its own with why (`VM did not answer: cannot connect (it refused
the connection)`), after the answer or the refusal, and in `--json` as `unreachable`.

Two machines with the same name are a clash in the board's machines, and so is another machine named as this one is.
`herdr-projects machines` says so and does not ask them. `list`, `details` and `show` do not ask them either. They name
each one on a line of its own (`VM was not asked: 2 machines are named VM …`). Its name before a task is refused, even
when it is this machine's own name: it is never taken for this machine's task. Give each machine a name of its own
(`herdr machine list`, or the `board.machines` setting).

An action on a name in a clash (`tell VM:web/1`, or a task to wait for, `--after VM:web/1`) is refused too, and
nothing is done: it never goes to the first machine of that name.

What a command prints names each task as the command meant it. When herdr's list of machines changes while it runs,
so that a machine's name it read stands for another machine by the time it prints (taken away, given to another
machine, now in a clash), what it would print is refused instead: what it did is done, but its words could name
another task. Look again (`herdr-projects machines`, `list`).

Another machine's words name its tasks in its own language: its ids, and its keys (`APP-1` there may be `web/1` here).
Its answers send its names (its repos and their keys), and every task its words name (an action's answer or refusal,
`details`, its `after` and what it waits for, a note in `list`) is written with that machine first, by those names,
before it is shown: `VM:web/1: archived`, `queued after VM:proj/1`. Titles and descriptions are never changed. A machine
on an older version sends no names: its words are not guessed at. The task as it was typed is said, with its machine,
then its words, marked as its own (`VM:web/1: done there. «web/1: archived» (that machine's own words…)`).
A task of another machine named in this machine's words (`queued after VM:web/1`) keeps its id there, even where this
machine has a repo of that name with a key: a line of `list` is named by its task's key, its words are left as they are.

## What waits for you on another machine

From the board of the machine you are on, another machine's tasks wait for you as this machine's do.

- **Counted, filtered, ordered.** With every machine shown, the filter row's **Needs you** counts the tasks of every
  machine, the Needs you filter shows them all, and in each machine's part of the list the tasks that need you come
  first.
- **Told here too.** A task always tells by its own machine's `board.notify`, as before. When another machine's
  task starts to wait for you (a question, needs you, ready to approve, failed), the board that reads that machine
  also tells you by this machine's `board.notify`: the bell, or your command, with `HERDR_PROJECTS_ID` set to
  `<machine>:<id>` (what `tell` and `details` take). Each event is told once on this machine, however many of its
  boards read it (the terminal board and the web board, which has no bell and tells only by a command); which ones were
  told is kept here, in `notify-far.json` (the task's id, its event and when its machine noted it), only ever added to
  and dropped after 30 days, so no answer, late or not, makes an event told twice; nothing is written on the other
  machine. What started to wait before this machine's boards first tried to read that machine is not told; what started
  after is, also when that machine did not answer at first. With `board.notify` set on both machines, you are told on both: that is
  expected. Set it to `none` on the one whose alerts you do not want. A machine that does not answer for a while
  changes nothing: what started to wait meanwhile is told at its next answer.
- **Your answer is noted there as yours.** A reply or a decision you give from this board to another machine's task is
  recorded on the task's machine exactly as one given there: your words in the task's `said-by.jsonl` with `by` `you`,
  and the `answered` line of that machine's measures journal with `by` `jean`.
- **Coordinators**, as the rules stood before this: only this machine's main Coordinator may be woken for another
  machine's task, by its autopilot, and only while an open board here heard that machine in the last 3 minutes
  ([autopilot](autopilot.md#other-machines)). Its `autopilot.when` events `done`, `added` and `approval` reach any task
  of that machine; `stuck` (failed, a question) only a task it added there itself (`add --on`). The `Board:` messages
  ([task news](task-news.md)), machine and project coordinators, and `approve.coordinator yes` stay with each machine's
  own tasks.

## Going into another machine's agent

Open another machine's task with `Enter` or **Full task** to see its details and reply there.

**Open conversation in Herdr** asks the task's machine to reopen the space and resume an exited agent in its existing
conversation. The attachment fills the current terminal over SSH, leaving the remote window's focus where it was.
Press `F12` to close the attachment and return to the same board page.

## A task's work settings travel with it

When you put an agent on another machine's task (or send that machine words that add one), your machine works out what
you set for it (you, and your entry for its repo) and sends that along. It is kept on the task as what it carried,
apart from anything else the task tracks. There it stands where that machine's own "you" would: under the task's own
settings and above the repo's file. `show <id>` there says `sent from <your machine>`.

Board settings (how many agents at once, the Watcher, the Coordinator) stay with each machine ([settings](settings.md)).

## Files you attach go with your words

Words for another machine's agent or Coordinator may name a file of this machine: one you attached (`@<path>`), or one
you dropped in the terminal (`/Users/you/Desktop/Screen\ Shot.png`, or in quotes), or a picture you pasted, which the
box shows as `[Image 1]` ([pictures pasted](image-paste.md)). Before the words go, the board sends
each such file over its own SSH link to that machine, and the words name it where it landed there. You copy nothing.

- **Where it lands:** for a task's agent, in that task's working folder there, under `.herdr-projects/files/`. For a
  Coordinator, in its own folder there, the same way. With no Coordinator there (the words become a task), in that
  machine's board folder, under `files/`. Git leaves the folder alone. A file kept there goes after 30 days.
- **What goes:** only a file that is on this machine. A folder, a path that is no file here, and a bare path into a
  system folder or a hidden one (`/etc/hosts`, `~/.zshrc`) are left as you typed them: they mean that machine's own.
- **Up to 8 MB a file.** A larger one is not sent.
- **When a file cannot go** (too large, the machine does not answer, it refuses), the board says why and sends none of
  your words: never a path the agent there cannot open.
- **A machine on an older version** cannot take files: the board says so. Update `herdr-projects` there.

## In the web UI (Ovis)

The web Board can show other machines, acts on their tasks, and opens their agents in the web UI's own view
of that machine, when the web UI has that machine as one of its PCs. The terminal board works in the web UI's terminal
view too, on this machine and on another. What works how, and what the board says when something is missing:
[the board in the web UI (Ovis)](web-ui.md).
