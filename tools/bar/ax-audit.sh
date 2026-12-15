#!/bin/sh
# Lists every control of one page as VoiceOver meets it, from the release build:
#   ./ax-audit.sh <out.txt> [snapshot options, e.g. --tab resources --view shelf]
# SwiftUI builds its accessibility elements only when an assistive client asks, so System Events
# asks while the page waits in a transparent window. Lines starting UNLABELLED are controls with
# nothing to say. Needs System Events to have Accessibility access (it asks once).
set -e
out=$1
shift
log=$(mktemp)
trap 'rm -f "$log"' EXIT
"$(dirname "$0")/.build/release/MathsBar" --snapshot "${out%.txt}.png" --ax "$out" "$@" >"$log" 2>&1 &
app=$!
for _ in $(seq 1 60); do
    grep -q "^waiting" "$log" && break
    sleep 0.5
done
osascript -e "tell application \"System Events\" to tell (first process whose unix id is $app) to get count of (entire contents of window 1)" >/dev/null
wait "$app"
