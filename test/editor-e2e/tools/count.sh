#!/bin/bash
# count.sh RUN: waits for a run of repeat.sh, and says how often each test was good (✓) and not (✘)
R=repos/toollyst/video-studio/actions; D=$(mktemp -d); trap 'rm -rf -- "$D"' EXIT
until [ "$(gh api "$R/runs/$1" --jq .status 2>/dev/null)" = completed ]; do sleep 40; done
for j in $(gh api "$R/runs/$1/jobs?per_page=50" --jq '.jobs[]|select(.name|startswith("editor")).id'); do
  gh api "$R/jobs/$j/logs" | sed -E 's/^.{29}//' > "$D/$j.log"
done
cat "$D"/*.log | python3 -I -c '
import collections, re, sys
c = collections.Counter()
for l in sys.stdin.buffer.read().decode("utf8", "replace").split("\n"):
    m = re.match(r"\s+(✓|✘|-)\s+\d+ (\[\w+\]) › (.*?)(?: \(([\d.]+m?s)\))?$", l)
    if m: c[(m[2], re.sub(r" \(repeat:\d+\)", "", m[3]), m[1])] += 1
for k, v in sorted(c.items()): print(v, *k)'
cat "$D"/*.log | grep -E "^ +Received:|^ +[-+] +\"" | sort | uniq -c | sort -rn | head -20
