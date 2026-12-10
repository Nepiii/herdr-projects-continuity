# A repo kept publishable

**This repo is public: the check refuses a file that would publish a secret, a personal path, a real machine's
address, a name of private work, a confidential term or an image nobody looked at.** It is part of `herdr-projects docs --guard`, so of
`npm run check`, of every CI run and of the board's check of a task. It reads what the repo would publish, from git and
not from the copy on disk: every file of git's index as the index holds it (a symbolic link: the path it points to),
and every new file not ignored, as it is on disk. Paths are listed with `-z`, so a path with an accent or a space is
read as it is. It checks each file's path and its content.

```
✖ docs/a.md:12: a personal path or a machine's address (mac-home)
✖ src/x.rs:4: a secret (aws-access-token)
✖ tests/y.rs:30: a confidential term
✖ tests/z.rs:7: a name of private work (ticket)
✖ fichier refusé n°1: its path holds a confidential term
✖ assets/shot.png: a binary file (an image, a video, a capture): not published unless .publishable allows it by path
Confidential terms: <n> checked, from the private list.
```

What it found is said by file, line and rule, never by the text it found: the check's output goes into logs. A
path that holds a confidential term, a personal path or a name of private work is never printed, on any line of the
guard (its size, its header, the publishable rules): it is `fichier refusé n°k`, numbered in the order of the paths.

## Secrets: gitleaks' own rules

The secrets are found by [gitleaks](https://github.com/gitleaks/gitleaks) with its default rules, as they are
(`.gitleaks.toml` extends them and adds nothing), run with no network on a copy of the repo's files. CI installs a
fixed version, its checksum checked (`.github/actions/gitleaks`), and there the check fails without it. On a machine
without gitleaks (or `HERDR_PROJECTS_GITLEAKS` naming it) the rest of the guard runs and the check goes on, but it
says `Secrets: not checked` and its last line never says the repo is publishable: `Whether the repo can be published is
NOT known`. CI checks the secrets before any merge.

A fake key a test needs is made in the test (`format!("{}{}", "AKIA", …)`), or shaped so that no rule takes it for a
real one (`sk_fake_…`).

## Paths, addresses, private work and images: `.publishable`

The other rules are in `.publishable`, at the repo's root:

| Line | Means |
|---|---|
| `place <name> <regex>` | a personal path (`/Users/<name>`, `/home/<name>`) or a real machine's address: an IP address of the internet or of a tailnet (IPv4 and Tailscale's IPv6), a tailnet name, an mDNS name (`<host>.local`), a cloud's internal host name |
| `private <name> <regex>` | a name of private work whose shape is known: a real ticket (`TCK-` and four digits), a board's real key, a private repo or one of its tools. The names themselves (clients, people, projects) go in the private list |
| `allow <regex>` | an example, not a real value: a match that fits it whole passes |
| `binary <path>` | a binary file a person has looked at |

An example in a test or a page uses what `.publishable` allows: `/Users/you`, `/home/me`, `100.64.0.x`,
`box.tail1.ts.net`, `home-mini.local`, `*.example`, the private and documentation address ranges, tickets `TCK-0001`
to `TCK-0999`, board keys such as `DEMO-12` or `SHOP-3`.

**A binary file is refused unless `.publishable` names it.** An image, a video or a PDF shows what was on a screen,
and no search of its bytes reads that. The repo holds no capture: what the board looks like is in its frames, text
the tests draw (`tests/frames/`). A binary file that must be there is looked at by a person, then named with
`binary <path>`.

## Confidential terms: a private list

The names of clients, shops, people and machines are not in the repo: listing them would publish them. They are in a
private file on your machine, `~/.config/herdr-projects/termes-confidentiels.txt` (`HERDR_PROJECTS_TERMS` names
another one): a term per line, `#` for a comment. A term is found in any case, as a whole word, with a space, `-`, `_`
or `.` between its words (`acme corp` finds `Acme-Corp`); a term with an accent is written with it and without.

Without that file the check says `Confidential terms: not checked` and goes on: the secrets, paths, addresses and
binary files are still checked. So the terms are checked only on a machine that holds the list. The check remembers
what passed with the list's state, so a changed list runs it again.

The list is never copied into the repo, a commit message, a pull request or a report: say how many were found, not
which.

Why not fingerprints of the terms in the repo (a sha256 of each)? A name of a shop or a client is a common word: a
dictionary of names gives back its sha256 in seconds, so the fingerprints would publish the list they hide.
