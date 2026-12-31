#!/usr/bin/env bash
# Installs packages of Ubuntu, from ~/debs when they were kept there. The server that has them
# sometimes sends nothing for minutes, and then everything would be red.
set -eu
debs="$HOME/debs"
if compgen -G "$debs/*.deb" > /dev/null; then
  sudo dpkg --install "$debs"/*.deb && exit
fi
mkdir -p "$debs/partial"
quick=(-o Acquire::http::Timeout=10 -o Acquire::Retries=8 -o "Dir::Cache::archives=$debs")
for _ in 1 2 3; do
  # Asking again helps, and soon.
  if sudo timeout -k 5 60 apt-get "${quick[@]}" update -qq &&
    sudo timeout -k 5 120 apt-get "${quick[@]}" install -yqq --no-install-recommends "$@"; then
    # Whoever keeps them may read them.
    sudo chown -R "$USER" "$debs"
    rm -rf "$debs/partial" "$debs/lock"
    exit
  fi
done
exit 1
