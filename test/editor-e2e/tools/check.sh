#!/bin/bash
# check.sh: what CI would say to the tests and the workflows, before a commit. It needs no build: the first
# time it gets what it needs into $KINO_OUT, or into /tmp/kino, in the versions of package.json.
set -e
cd "$(git rev-parse --show-toplevel)"; ROOT=$PWD
K=${KINO_OUT:-/tmp/kino}/check; mkdir -p "$K"
V=$(node -p 'const d=require("./package.json").devDependencies; ["@biomejs/biome","@playwright/test","@types/node","typescript"].map((n)=>n+"@"+d[n]).join(" ")')
if [ "$V" != "$(cat "$K/versions" 2>/dev/null)" ]; then
  [ -f "$K/package.json" ] || echo '{"private":true}' > "$K/package.json"
  # shellcheck disable=SC2086
  (cd "$K" && PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1 npm install --no-audit --no-fund --silent $V)
  [ -x "$K/py/bin/typos" ] || { python3 -m venv "$K/py" && "$K/py/bin/pip" install -q typos zizmor; }
  echo "$V" > "$K/versions"
fi
cat > "$K/tsconfig.json" <<J
{ "extends": "$ROOT/tsconfig.json",
  "compilerOptions": { "types": ["node"], "typeRoots": ["$K/node_modules/@types"],
    "paths": { "@playwright/test": ["$K/node_modules/@playwright/test"] } },
  "include": ["$ROOT/test/**/*.ts"] }
J
bad=0
"$K/node_modules/.bin/biome" check --error-on-warnings . || bad=1
"$K/node_modules/.bin/tsc" --noEmit -p "$K/tsconfig.json" || bad=1
"$K/py/bin/typos" test .github || bad=1
env -u GH_TOKEN "$K/py/bin/zizmor" --offline -q .github || bad=1
python3 -I "$(git ls-files test/editor-e2e/tools/english.py)" $(git ls-files test/editor-e2e | grep -E '\.(md|sh|json)$') || bad=1
[ $bad = 0 ] && echo "all good"
exit $bad
