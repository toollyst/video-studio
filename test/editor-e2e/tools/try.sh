#!/bin/bash
# try.sh NAME 'FILES': runs some files of the tests on GitHub, as they lie in the folder now, committed
# or not. It uses the branch editor-NAME and leaves your own branch and index alone.
# FILES is a part of a file name or a pattern, such as 'slip|trim'. NIGHT=1 before it is the long version.
set -e
[ -n "$2" ] || { sed -n 2,4p "$0"; exit 1; }
cd "$(git rev-parse --show-toplevel)"
W=$(mktemp -d); trap 'rm -rf -- "$W"' EXIT
cp "$(git rev-parse --git-path index)" "$W/index"; export GIT_INDEX_FILE="$W/index"
git add -A test
git show HEAD:.github/workflows/editor-e2e.yml |
  sed "s/  ONLY: \${{ inputs.only }}/  ONLY: $2\n  KINO_SAYS: 1/; ${NIGHT:+s/^  KINO_EVERY: .*/  KINO_EVERY: 1/}" > "$W/wf.yml"
git update-index --cacheinfo "100644,$(git hash-object -w "$W/wf.yml"),.github/workflows/editor-e2e.yml"
c=$(git commit-tree "$(git write-tree)" -p HEAD -m "Try some tests alone")
unset GIT_INDEX_FILE
git push -q -f origin "$c:refs/heads/editor-$1"
sleep 12
gh api "repos/toollyst/video-studio/actions/runs?branch=editor-$1&per_page=1" --jq '.workflow_runs[]|"\(.id) \(.status) \(.html_url)"'
