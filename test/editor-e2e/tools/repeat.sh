#!/bin/bash
# repeat.sh NAME TIMES FILES...: the same tests TIMES times on each of ten machines, as they are in HEAD
# or in BASE=commit. FILES can be file.spec.ts:LINE. It uses the branch editor-NAME; then count.sh RUN.
set -e
[ -n "$3" ] || { sed -n 2,3p "$0"; exit 1; }
cd "$(git rev-parse --show-toplevel)"
N=$1; T=$2; shift 2; BASE=${BASE:-HEAD}
W=$(mktemp -d); trap 'rm -rf -- "$W"' EXIT
export GIT_INDEX_FILE="$W/index"; git read-tree "$BASE"
git show "$BASE:.github/workflows/editor-e2e.yml" | T="$T" F="$*" python3 -I -c '
import os, sys
s = sys.stdin.read()
a = "pnpm run editor --test-list mine.txt"
assert s.count(a) == 1, "the workflow has changed, so this script has to change too"
s = s.replace(a, "pnpm run editor --repeat-each " + os.environ["T"] + " " + os.environ["F"])
s = s.replace("  ONLY: ${{ inputs.only }}", "  ONLY: some", 1).replace("--list ${ONLY:+\"$ONLY\"}", "--list")
print(s, end="")' > "$W/wf.yml"
git update-index --cacheinfo "100644,$(git hash-object -w "$W/wf.yml"),.github/workflows/editor-e2e.yml"
c=$(git commit-tree "$(git write-tree)" -p "$BASE" -m "Repeat some tests")
unset GIT_INDEX_FILE
git push -q -f origin "$c:refs/heads/editor-$N"
sleep 12
gh api "repos/toollyst/video-studio/actions/runs?branch=editor-$N&per_page=1" --jq '.workflow_runs[]|"\(.id) \(.status) \(.html_url)"'
