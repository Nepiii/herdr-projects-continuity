# The pane a task's agent starts in

**The board starts a task's agent only in a pane of the task's own, in its working folder.** This holds for a first
delegation, for delegating again (with another program too), for a reply that starts an exited agent again, for
going into a task, and for waking an agent that slept. An agent the board starts there is the task's: its
`report --state ready` is taken.

Why it matters: after herdr restarts, the pane id a task saved can come back with a new terminal and its shell in your
home folder. It can even come back with another conversation in it. An agent started in that pane worked outside its
worktree, and the board refused its `ready` (PRJ-106). A start typed there could also go into the other program
(MNG-10).

## How the board picks the pane

- **The saved pane is kept** while it is the task's: its terminal is one the task's agent was seen in, it is in the
  task's working folder, and it is no coordinator's. A pane with a new terminal whose program runs in the task's folder
  is kept too: that is its own agent after herdr restarted, before a reading took that terminal in.
- **Otherwise the board opens a pane of the task's own, in its working folder.** It splits one in the task's own space,
  or opens the space again from its worktree. It never types anything into the old pane, and it leaves whatever runs
  there alone.
- **Another program in the task's pane, outside its folder, is not its agent.** The task's row says its agent is gone,
  and a reply starts the agent again in a pane of its own instead of talking to that program.

The code is `crates/flow/src/flow/pane_owner.rs` (`saved_pane`, `free_pane`). The tests are in
`tests/lifecycle/own_pane.rs`.
