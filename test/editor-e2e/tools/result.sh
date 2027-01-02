#!/bin/bash
# result.sh RUN|newest: waits for a run of the workflow "Editor" (newest: of a push to main), says what
# came out, and writes the pictures of what failed to $KINO_OUT, or to /tmp/kino.
cd "$(dirname "$0")" || exit 1
R=repos/toollyst/video-studio/actions; i=$1
while :; do
  if [ "$1" = newest ]; then q="$R/workflows/editor-e2e.yml/runs?branch=main&event=push&per_page=1"; f=.workflow_runs[0]; else q="$R/runs/$i"; f=.; fi
  s=$(gh api "$q" --jq "$f|\"\(.id) \(.status) \(.conclusion) \(.head_sha[0:8])\"" 2>/dev/null)
  case "$s" in *" completed cancelled"*) [ "$1" = newest ] || break;; *" completed "*) break;; esac
  sleep 45
done
echo "$s"; i=${s%% *}; O=${KINO_OUT:-/tmp/kino}/$i; mkdir -p "$O"
j=$(gh api "$R/runs/$i/jobs?per_page=60" --jq '.jobs[]|select(.name=="together").id')
[ -n "$j" ] && gh api "$R/jobs/$j/logs" | sed -E 's/^.{29}//' > "$O/together.log"
sed -n '/^## Editor/,/Seconds of each/p' "$O/together.log" | cut -c1-300 | head -70
grep -E "functions are used|no test, and|^### Pairs" "$O/together.log"
a=$(gh api "$R/runs/$i/artifacts?per_page=80" --jq '.artifacts[]|select(.name=="report").id')
[ -n "$a" ] && gh api "$R/artifacts/$a/zip" > "$O/report.zip" && python3 -I fails.py "$O"
