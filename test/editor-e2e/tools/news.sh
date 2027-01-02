#!/bin/bash
# news.sh: what is new since it was asked last: the demo, commits, comments and the state of issues.
# It keeps what it knows in $KINO_OUT, or in /tmp/kino. The first time it only says how things stand.
# Our comments and those of the developer come from the same account, so tell them apart by reading,
# and call "news.sh" once right after you have posted something yourself.
R=repos/toollyst/video-studio; O=${KINO_OUT:-/tmp/kino}/news; mkdir -p "$O"
new() { # NAME: says which lines on stdin were not there the last time
  cat > "$O/$1.now"; [ -s "$O/$1.now" ] || { echo "$1: nothing came back, look yourself"; return; }
  if [ -f "$O/$1" ]; then grep -vxF -f "$O/$1" "$O/$1.now" | sed "s/^/NEW $1: /"; else head -5 "$O/$1.now" | sed "s/^/$1: /"; fi
  mv "$O/$1.now" "$O/$1"
}
gh api "$R/deployments?per_page=1" --jq '.[]|"\(.sha[0:8]) published \(.created_at)"' | new demo
gh api "$R/commits?sha=main&per_page=40" --jq '.[]|select(.parents|length<2)|"\(.sha[0:8]) \(.commit.message|split("\n")[0])"' | new commit
gh api "$R/issues?state=all&per_page=100" --jq '.[]|select(.pull_request==null)|"#\(.number) \(.state) \(.state_reason // "") \(.title)"' | new issue
gh api "$R/issues/comments?sort=created&direction=desc&per_page=100" --jq '.[]|"#\(.issue_url|split("/")|last) \(.id) \(.created_at) \(.body|gsub("\\s+";" ")|.[0:160])"' | new comment
