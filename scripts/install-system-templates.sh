#!/usr/bin/env bash
# Puts the standard templates of Glyphra in the shared templates folder of this computer, where
# every user can read and change them (no administrator needed on macOS):
#
#   macOS  /Users/Shared/Glyphra/Templates/<language>
#   Linux  /usr/local/share/glyphra/templates/<language>   (sudo is used when needed)
#
# The templates are the ones built into the app; the app reads them from this folder. It uses the
# folder of the language of the interface, and the English one (en-US) when that has none.
# Templates that are not the app's own (made or changed with Glyphra by users) are not touched;
# the app's own are replaced by this version.
#
# Usage: scripts/install-system-templates.sh [--binary PATH] [--languages "en-US nl-NL ..."] [--dest DIR]
#   --binary     the glyphra program (default: the installed app, else target/release or target/debug)
#   --languages  the language folders to fill with the (English) templates; default "en-US"
#   --dest       another Templates folder than the shared one (for tests)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bin=""
languages="en-US"
dest=""

while [ $# -gt 0 ]; do
  case "$1" in
    --binary) bin="$2"; shift 2 ;;
    --languages) languages="$2"; shift 2 ;;
    --dest) dest="$2"; shift 2 ;;
    -h|--help) sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "Unknown option: $1 (see --help)" >&2; exit 2 ;;
  esac
done

case "$(uname -s)" in
  Darwin) shared="/Users/Shared/Glyphra/Templates" ;;
  Linux)  shared="/usr/local/share/glyphra/templates" ;;
  *) echo "This script is for macOS and Linux. On Windows the folder is %PUBLIC%\\Glyphra\\Templates\\<language>." >&2; exit 1 ;;
esac
dest="${dest:-$shared}"

if [ -z "$bin" ]; then
  for c in "/Applications/Glyphra.app/Contents/MacOS/glyphra" "$here/target/release/glyphra" "$here/target/debug/glyphra" "$(command -v glyphra || true)"; do
    if [ -n "$c" ] && [ -x "$c" ]; then bin="$c"; break; fi
  done
fi
if [ -z "$bin" ] || [ ! -x "$bin" ]; then
  echo "Glyphra was not found. Build it (./build.sh) or give its path with --binary." >&2
  exit 1
fi

# the templates are made in a work folder first: the program needs no rights on the shared folder
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
"$bin" --install-templates "$work/templates"

# sudo only when the folder is not ours to write (Linux)
sudo_cmd=""
parent="$dest"
while [ ! -e "$parent" ]; do parent="$(dirname "$parent")"; done
if [ ! -w "$parent" ]; then
  sudo_cmd="sudo"
  echo "The folder $dest needs administrator rights to be created."
fi

for lang in $languages; do
  case "$lang" in *[!A-Za-z0-9_-]*|"") echo "Not a language code: $lang" >&2; exit 2 ;; esac
  target="$dest/$lang"
  $sudo_cmd mkdir -p "$target"
  # the app's own templates of an earlier version go; the files of the users stay
  find "$work/templates" -maxdepth 1 -type f \( -name '*.mtd' -o -name '*.mts' -o -name '*.mtp' \) -print0 |
    while IFS= read -r -d '' f; do $sudo_cmd cp -f "$f" "$target/"; done
done

# everyone may add, change and delete templates here
$sudo_cmd chmod -R a+rwX "$dest"
$sudo_cmd find "$dest" -type d -exec chmod 777 {} +
if [ "$dest" = "$shared" ]; then
  top="$(dirname "$dest")"
  $sudo_cmd chmod 777 "$top" 2>/dev/null || true
fi

count="$(find "$work/templates" -maxdepth 1 -type f | wc -l | tr -d ' ')"
echo "$count templates installed in: $dest (languages: $languages)"
