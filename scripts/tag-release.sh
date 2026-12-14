#!/bin/sh
# Gives every merge on main its release (run by .github/workflows/tag-release.yml, in a checkout of the repo).
#
# It works on the tip of origin's main, never on an older commit: two merges close together are both in what it does.
# The version is read as each file is written, never as a line of text: Cargo.toml's [workspace.package] (or
# [package]) and herdr-plugin.toml's own, as TOML (python3's tomllib). The two must be the same string, and a version
# (digits and dots, a `-`/`+` suffix: no space, no line), or the run stops with an error that lists them, tagging
# nothing and starting nothing. package.json, which only runs the tests, is not compared.
# Nothing is ever pushed on main (its protection asks every commit for the `check` job): main's manifests keep the
# version a pull request last gave them, and the newest release is the highest tag `v<digits and dots>`.
# - The manifests' version above every tag (a pull request raised it): the tag `v<version>` is made on the tip.
# - Else, a delivered file changed since the commit of main the newest release was built from (anything but docs/,
#   tests/, .github/, scripts/ save the linker's, the top folder's .md files, package.json, LICENSE and the repo's own
#   settings): that release's patch number plus one is written in Cargo.toml, herdr-plugin.toml, Cargo.lock (the
#   workspace's own crates) and package.json, in a commit on top of main's tip that main never gets, and that commit
#   is tagged. The release is built from the tag, so the program says its own version.
# - Else nothing is done.
# A tag is made by pushing that one ref (a push of a tag that is there is refused: of two runs one wins, and the other
# starts again from the tags as they are then), then release.yml is started with it: a tag pushed with the workflow's
# own token starts no other workflow, a dispatch does. A tag is never moved nor written again. Needs GH_REPO, a
# logged-in `gh`, and `origin` to push the tag to.
set -eu

# the first python with tomllib (3.11 or newer): a Mac's own python3 is older
py=$(for p in python3 python3.14 python3.13 python3.12 python3.11; do "$p" -c 'import tomllib' 2>/dev/null && { echo "$p"; break; }; done)
[ -n "$py" ] || { echo "::error::no python3 3.11 or newer (tomllib) to read the versions: no tag"; exit 1; }

# Prints the version, or the two as found, with the error, and fails.
read_version() {
  "$py" -I - <<'EOF'
import json, re, sys, tomllib
def toml(p):
    with open(p, "rb") as f: return tomllib.load(f)
def get(f):
    try: v = f()
    except (KeyError, TypeError): return None
    except Exception as e: return "unreadable (%s)" % e
    return v if isinstance(v, str) else None
def cargo():
    c = toml("Cargo.toml")
    w = c.get("workspace", {}).get("package", {}).get("version")
    return w if isinstance(w, str) else c["package"]["version"]
found = {"Cargo.toml": get(cargo), "herdr-plugin.toml": get(lambda: toml("herdr-plugin.toml")["version"])}
a, b = found.values()
if a is None or a != b or not re.fullmatch(r"[0-9]+(\.[0-9]+)*([-+][0-9A-Za-z.-]+)?", a):
    said = ", ".join("%s=%s" % (k, "none" if v is None else json.dumps(v)) for k, v in found.items())
    print("::error::the versions differ, no tag and no release: " + said)
    sys.exit(1)
print(a)
EOF
}

# Writes version $2 in place of $1 in the four files, then reads them again: fails unless both manifests say $2.
write_version() {
  "$py" -I - "$1" "$2" <<'EOF'
import json, re, sys, tomllib
old, new = sys.argv[1], sys.argv[2]
def section_line(path, sections):
    # the `version = "old"` line of the first of `sections` the file has ("" is the top, before any [section])
    lines = open(path).read().split("\n")
    for want in sections:
        cur = ""
        for i, l in enumerate(lines):
            m = re.match(r"\s*\[([^\]]*)\]\s*(#.*)?$", l)
            if m: cur = m.group(1).strip(); continue
            if cur == want and re.fullmatch(r'\s*version\s*=\s*"%s"\s*(#.*)?' % re.escape(old), l):
                lines[i] = l.replace('"%s"' % old, '"%s"' % new, 1)
                open(path, "w").write("\n".join(lines)); return
    sys.exit("::error::no version %s to raise in %s" % (old, path))
section_line("Cargo.toml", ["workspace.package", "package"])
section_line("herdr-plugin.toml", [""])
lock = open("Cargo.lock").read()
blocks = lock.split("\n[[package]]\n")
for i, b in enumerate(blocks):
    if i and "\nsource = " not in b and re.search(r'^version = "%s"$' % re.escape(old), b, re.M):
        blocks[i] = re.sub(r'^version = "%s"$' % re.escape(old), 'version = "%s"' % new, b, count=1, flags=re.M)
open("Cargo.lock", "w").write("\n[[package]]\n".join(blocks))
try:
    p = open("package.json").read()
    open("package.json", "w").write(re.sub(r'("version"\s*:\s*)"%s"' % re.escape(old), r'\g<1>"%s"' % new, p, count=1))
except FileNotFoundError: pass
c = tomllib.load(open("Cargo.toml", "rb"))
got = (c.get("workspace", {}).get("package", {}).get("version") or c["package"]["version"], tomllib.load(open("herdr-plugin.toml", "rb"))["version"])
if got != (new, new): sys.exit("::error::the version written reads %s, not %s" % (got, new))
EOF
}

# The delivered files that differ between $1 and HEAD, one a line.
delivered() {
  git diff --name-only "$1" HEAD -- | while IFS= read -r f; do
    case "$f" in
      scripts/ld/*|scripts/linker.sh) echo "$f" ;;
      docs/*|tests/*|.github/*|scripts/*) ;;
      */*) echo "$f" ;;
      *.md|package.json|LICENSE|.gitignore|.risk-paths|.herdr-projects.json|.herdr-superwork.json) ;;
      *) echo "$f" ;;
    esac
  done
}

# The newest release: the highest tag v<digits and dots> (printed without its `v`), or nothing when there is none.
newest() {
  git tag -l 'v[0-9]*' | "$py" -I -c '
import re, sys
v = [l.strip()[1:] for l in sys.stdin if re.fullmatch(r"v[0-9]+(\.[0-9]+)*", l.strip())]
print(max(v, key=lambda s: [int(x) for x in s.split(".")]) if v else "")'
}
# Whether version $1 is above version $2 (an empty $2 is below every version).
above() {
  "$py" -I -c '
import re, sys
n = lambda s: [int(x) for x in re.match(r"[0-9.]*", s).group(0).strip(".").split(".") if x]
sys.exit(0 if n(sys.argv[1]) > n(sys.argv[2]) else 1)' "$1" "$2"
}

# Makes tag $1 on commit $2 with a push of that one ref (refused when the tag is there: of two runs one wins), then
# starts its release. A push refused because the tag is there returns 1, and nothing is started: the caller starts
# again from what is there. Any other refusal stops the run.
tag_and_release() {
  if ! git push -q origin "$2:refs/tags/$1"; then
    git ls-remote --exit-code -q origin "refs/tags/$1" >/dev/null && return 1
    echo "::error::could not push the tag $1, and it is not there: no release"; exit 1
  fi
  echo "made $1 on $2"
  if ! gh workflow run release.yml --ref "$1" -f tag="$1"; then
    echo "::error::$1 is made but release.yml did not start: start it by hand with $1 (a run again of this one stops at the tag)"
    exit 1
  fi
  echo "started release.yml for $1"
}

# The whole run is one function, read before it starts: it checks out other commits, this file among them.
main() {
  for attempt in 1 2 3 4 5; do
    git fetch -q --force --tags origin main
    git checkout -q --detach FETCH_HEAD
    tip=$(git rev-parse HEAD)
    version=$(read_version) || { printf '%s\n' "$version"; exit 1; }
    last=$(newest)
    # A version a pull request raised above every release: tagged on main's tip as it is.
    if ! git rev-parse -q --verify "refs/tags/v$version" >/dev/null && above "$version" "$last"; then
      tag_and_release "v$version" "$tip" && exit 0
      echo "v$version was made meanwhile (try $attempt): again from what is there now"; continue
    fi
    # What the newest release was built from: its own commit when it is on main, else the commit of main its version
    # commit was made on (its first parent).
    base=$(git rev-parse "v$last^{commit}")
    if ! git merge-base --is-ancestor "$base" "$tip"; then
      base=$(git rev-parse -q --verify "$base^1") && git merge-base --is-ancestor "$base" "$tip" ||
        { echo "::error::v$last is made neither on main nor on a version commit of main: raise the version by hand, no tag"; exit 1; }
    fi
    changed=$(delivered "$base")
    if [ -z "$changed" ]; then echo "v$last is there already and nothing delivered changed since: nothing to do"; exit 0; fi
    case "$last" in *.*) next="${last%.*}.$((${last##*.} + 1))" ;; *) next=$((last + 1)) ;; esac
    echo "v$last is there already, and since then: $(printf '%s' "$changed" | tr '\n' ' ')"
    write_version "$version" "$next"
    git add Cargo.toml herdr-plugin.toml Cargo.lock
    [ -e package.json ] && git add package.json
    git -c user.name="github-actions[bot]" -c user.email="41898282+github-actions[bot]@users.noreply.github.com" \
      commit -q -m "Version $next" -m "$(git log --format='- %s' "$base..$tip" -- | head -n 30)"
    tag_and_release "v$next" "$(git rev-parse HEAD)" && exit 0
    echo "v$next was made meanwhile (try $attempt): again from what is there now"
  done
  echo "::error::the tags kept moving: no version made after 5 tries"
  exit 1
}
main "$@"; exit $?
