//! What `herdr-projects help` prints: every command, in a few words each.
pub const HELP: &str = r#"herdr-projects: a work board for herdr

  herdr-projects                     open the board here (in herdr: bind a key to the plugin action "open")
  herdr-projects add <title> [--desc TEXT] [--plan PATH] [--proposition] [--repo NAME|PATH] [--delegate] [--after ID[,ID…]] [--<setting> VALUE ...] [--research|--no-research] [--chat|--no-chat] [--on MACHINE]
                                      (--research: research only, short for --research.only true. Its agent changes
                                       nothing in the repo; the result is a report. --no-research: not research only,
                                       where a default says it is. --chat: chat only, short for --chat.only true: a
                                       conversation that changes nothing and ends only when you say: finish <id>.
                                       --plan: the document that says what it is to deliver, a file of the repo or an
                                       absolute path; --proposition: it is a proposition, a task --after it its build.
                                       --on: add it on another machine the board knows, as that machine adds its own)
  herdr-projects add --from-pr N [--repo NAME|PATH] [--plan PATH]
                                      take an open pull request that was opened outside the board through its check,
                                      review, QA and merge, on its own branch; an agent starts only for work sent back
  herdr-projects list [--archived] [--all] [--pinned] [--query TEXT] [--here] [--json]
                                      (every task named by its machine, Mac:WEB-1, with every other machine's,
                                       VM:web/108, and a line for a machine that did not answer; --here: this
                                       machine's only. details and show find a task on any machine)
  herdr-projects report <id> --state idle|working|blocked|ready|dropped|done|error [--kind question|permission|auth|other]
                         [--msg TEXT] [--suggest TEXT] [--title TEXT]
                         blocked: --motif regle-metier|acces|message-tiers|outil-en-panne|choix-code-local|test-local
                         --question TEXT (one line, up to 80 characters, ending in ?), [--suggest TEXT] (one non-empty line),
                         --pourquoi TEXT (1 to 3 bullets, one flag per bullet, each up to 100 characters)
                         for a result, use --state working --eta MINUTES and end your turn
                         [--progress 0-100] [--eta MINUTES]   (your own task, with --state working: how far, and minutes left;
                                                               ready: run by a task's own agent, its work is finished;
                                                               dropped: by a task's own agent, nothing to do: it waits for you to finish it)
  herdr-projects report <id> --choix --question TEXT --option TEXT --pourquoi TEXT --preuve TEXT [--commit SHA]
                                      (a task's own agent notes a choice it took, and goes on; one that changes files is in
                                       a commit of its own, whose message ends with "Choix: <id>#<number>", or the key)
  herdr-projects choix                         the choices agents took that you did not reread yet, on this machine
  herdr-projects choix ok <id> <number>        that one is fine: it leaves the list
  herdr-projects choix corriger <id> <number> "<text>"
                                      (that one is to correct: your words go to its agent, or for a finished task to a
                                       new task of its repo; the open tasks after it are told)
  herdr-projects describe <id> <text>          write or replace a task's description
  (a title is at most 60 characters: a longer one is shortened at a word, its full text kept in the description)
  (an <id> is repo/134; every repo has a short key, made from its name, and HSW-134 names the same task, in any
   letter case. Another key: herdr-projects set repo.key HSW --repo NAME; the old one still names its tasks)
  herdr-projects delegate <id> [--after ID[,ID…]|--now] [--fresh] [--<setting> VALUE ...] [--research|--no-research] [--chat|--no-chat]
                                      any work setting, for this task only: --reviewer.agent claude --merge.by itself
                                      (a refused option changes nothing on the task)
                                      --after: start only once those tasks (of any repo here, or of another machine:
                                       vm-yew:ELA-3) are done, by itself;
                                      --now: start a task that waits without waiting;
                                      --fresh: its agent in a new conversation, told where the work stands
  herdr-projects after <id> [ID[,ID…] | --clear]   what a task waits for: shown, changed, or dropped (it starts then)
  herdr-projects tell <id> <text>              send a message to the task's agent
  herdr-projects stop <id>                     stop its agent
  herdr-projects approve <id> [--anyway] [--why TEXT]   merge finished work that waits for approval (--anyway: also when its
                                                review, its risk review or its pull request's checks on GitHub failed; --why: the
                                                reason, kept with a coordinator's yes; both on a task the board's own check
                                                stopped, GitHub's checks green on its commit);
                                                on a task whose plan is ready (plan.approve you): yes to the plan, the build starts.
                                                tell <id> <text> there sends the plan back with those words
  herdr-projects pick <id> <letter>            keep one of a task's several attempts (attempts.by); the others' tabs close
  herdr-projects review <id>                   send the reviewer's findings back to the agent
  herdr-projects retry <id>                    send the saved error back to the agent; on a task a limit stopped: continue
  herdr-projects retry <id> --fresh            its agent started again in a new conversation (same worktree, branch and
                                                settings), told the task, where the work stands and what waited
  herdr-projects fix <id>                      send failure details to the agent (never approves a merge)
  herdr-projects finish <id>                   finish anyway, when the agent stopped without a summary or at a limit,
                                                or when its agent stopped with no report (its row "At rest, no report");
                                                on a chat-only task: end the conversation, as it is
  herdr-projects details <id>                  failure details, review, next steps, and what it used against its limits
  herdr-projects archive|restore|clear <id>
  herdr-projects merge-then <id>               run again the after-merge step (merge.then) of a task whose step failed
                                                or waits for your OK; it runs by itself too after another step of its repo
  herdr-projects reopen <id> [--session ID]    a task done, dropped or archived: its window again, its agent resumed in its
                                                own last conversation (or the one --session names), in the folder it worked
                                                in, made again if it was cleaned up; then a chat until finish <id>, which puts
                                                it back as it was. A task under way: its space opened, its agent started again
  herdr-projects pin|unpin <id | machine | project> [--on MACHINE]
                                                pin a task, a machine or a project (or unpin it): it gets a yellow pin mark ★ and
                                                shows under the board's Pinned filter. --on MACHINE: a project of another machine
  herdr-projects archive --done [--repo NAME]  archive every done task of that repo (or of every repo) in one go; one
                                                that works, waits, is to do or is pinned stays, and is counted
  herdr-projects archive|restore --repo NAME [--on MACHINE]
                                                archive a whole project with its tasks (what works or waits is stopped
                                                first; its coordinator stops, its automations go off), or bring it back
                                                with its tasks as they were. Nothing on disk or GitHub is deleted.
                                                --on MACHINE: a project of another machine, done there
  herdr-projects set <name> <value> [--repo NAME | --task ID | --automation NAME | --main-coordinator | --machine-coordinator | --project-coordinator REPO]
                                      change a setting: for you, for your entry for one repo, for one task, for an automation,
                                      or for one coordinator (its coordinator.* and autopilot.* settings)
  herdr-projects unset <name> [--repo NAME | --task ID | the same coordinator flags]
                                      back to what it would be without that answer
  herdr-projects show [<id>] [--repo NAME]     every setting and the place it came from; without an id, your own
                                      (a program setting, such as worker.agent, takes claude, codex, pi or another
                                       program herdr can start, as agy/gemini-3-pro; one that cannot do that role is
                                       refused with the reason)
  herdr-projects models [PROGRAM]              the model names each program takes, written as a setting writes them
                                      (codex/<model>); a name it does not take is refused when it is set
  herdr-projects automations [add|show|change|on|off|run|firings|remove] …
                                      tasks made on a schedule or when something happens on the board; each firing adds
                                      a task and puts an agent on it. `herdr-projects automations help` says how
  herdr-projects coordinator                   the Coordinator (the agent behind the board's box): who it is, how it stands
  herdr-projects coordinator tell <text> [--delegate]
                                                say something to it (it is started when it is not running); --delegate is
                                                the board's tab: what it adds from this message gets an agent at once
  herdr-projects coordinator where             where the human was when they last wrote to it from the board (for the Coordinator itself)
  herdr-projects coordinator restart           start its program again, in the same conversation
  herdr-projects coordinator new [--agent KIND[/MODEL]] [--effort E]
                                                a fresh one; with options, that choice is for this one only
  herdr-projects coordinator stop              close it; the next message starts it again where it left off (words still waiting go in then)
  herdr-projects coordinator --machine …       the same for this machine's machine coordinator
  herdr-projects coordinator --project REPO …  the same for a repo's project coordinator
  herdr-projects coordinator --project REPO open
                                                go to its pane in herdr, with nothing said to it (it is started when it is not running)
  herdr-projects autopilot                     every coordinator of this machine, with its autopilot (docs/autopilot.md)
  herdr-projects autopilot show [--machine | --project REPO]
                                                one coordinator's autopilot as it stands now: goal, today's counts,
                                                its tasks under way, its settings
  herdr-projects autopilot on [--machine | --project REPO] [--goal TEXT] [--autopilot.<name> VALUE …]
                                                put a coordinator on autopilot: the board wakes it to work toward its goal,
                                                within its limits; the values given are for this time only
  herdr-projects autopilot off [--machine | --project REPO | --all]
                                                off again (--all: every coordinator of this machine)
  herdr-projects --skill                       instructions an agent can load
  herdr-projects machines                      other machines: whether each answers, its version and free disk, or why not
                                                and what to do; and whether another machine could ask this one
  herdr-projects sweep [--dry]                 remove what ended tasks left behind now: their temporary files, agents'
                                                files for worktrees that are gone, old build output (docs/disk-space.md);
                                                --dry: only say what would go
  herdr-projects web-ui [link|unlink]          the board inside the web UI (Ovis): how it stands; point the web UI's shared link at it, or back
  herdr-projects voice [end|test]              voice calls here: where the ElevenLabs key is found (ELEVENLABS_API_KEY,
                                                or ~/.herdr-projects/settings/elevenlabs.json), the call helper on this
                                                computer, how the last call sounded, a call on now; end hangs it up;
                                                test tries this computer's sound for a call (a tone, the microphone)
  herdr-projects version                       this program's version, and where it is
  herdr-projects install                       write the launcher in the data folder (agents and hooks run it) for this program
  herdr-projects doctor                        the health check: the program and its launcher, the plugin in herdr, the
                                                agent programs and their settings, other machines, disk space, leftovers
                                                to clean, older installs; each problem with what to do (exits 1 on one)
  herdr-projects update [VERSION]              this program, in place, from the newest release (or that version)
  herdr-projects install-note installed|failed <version> <was> [why]
                                      (scripts/install-release.sh: a line in measures.jsonl, installed or install-failed)
  herdr-projects remove-extras                 take out what the plugin added outside its own folders (the how-to
                                                files, its blocks in herdr's config); run it before unlinking
"#;
