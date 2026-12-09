#!/usr/bin/env bash
# What did upstream Yami (the project Neri forked from) do since the last time somebody looked?
#   tools/upstream-watch.sh            list the new commits (nothing is changed)
#   tools/upstream-watch.sh --seen     record upstream's current head as reviewed (after you have looked)
# The last reviewed commit is in tools/upstream-seen.txt. Nothing is merged: ideas are taken by hand, with a record in the plan or an ADR.
set -euo pipefail
cd "$(dirname "$0")/.."
UP="${NERI_UPSTREAM:-Trendorin/yami}"
SEEN_FILE="tools/upstream-seen.txt"
api() { curl -fsS --max-time 20 -H "Accept: application/vnd.github+json" ${GH_TOKEN:+-H "Authorization: Bearer $GH_TOKEN"} "https://api.github.com/repos/$UP/$1"; }
head_sha="$(api commits/HEAD | python3 -c 'import json,sys; print(json.load(sys.stdin)["sha"])')" || { echo "upstream-watch: GitHub did not answer (rate limit? set GH_TOKEN)" >&2; exit 1; }
if [[ ${1:-} == --seen ]]; then
  printf '%s\n' "$head_sha" >"$SEEN_FILE"
  echo "upstream-watch: recorded ${head_sha:0:10} as reviewed"
  exit 0
fi
seen="$(head -n1 "$SEEN_FILE" 2>/dev/null || true)"
if [[ -z $seen ]]; then
  echo "upstream-watch: nothing recorded yet. Look at https://github.com/$UP/commits, then: tools/upstream-watch.sh --seen"
  exit 0
fi
if [[ $seen == "$head_sha" ]]; then
  echo "upstream-watch: no new commits at $UP since ${seen:0:10}"
  exit 0
fi
api "compare/$seen...$head_sha" | python3 -c '
import json, sys
d = json.load(sys.stdin)
cs = d.get("commits", [])
ahead = d.get("ahead_by", len(cs))
print("upstream-watch: %d new commit(s) (ahead by %d)" % (len(cs), ahead))
for c in cs[-60:]:
    print(" ", c["sha"][:10], c["commit"]["author"]["date"][:10], c["commit"]["message"].splitlines()[0][:100])
print("after looking: tools/upstream-watch.sh --seen")
'
