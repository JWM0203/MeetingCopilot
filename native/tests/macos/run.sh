#!/bin/bash
# Developer-only. The default validation uses no devices, credentials or network.
set -euo pipefail
umask 077
cd "$1"
app="$PWD/MeetingCopilotAudioTest.app"
codesign --verify --strict --deep "$app"
nm -gU "$app/Contents/MacOS/libMeetingBridge.dylib" | grep -q ' _mc_fixture_only$'
dir=$(mktemp -d "$PWD/run-XXXXXXXX")
mkdir "$dir/profile"
options=(--env "MC_NATIVE_HOME=$dir/profile" --stdout "$dir/out" --stderr "$dir/errors")
if [[ $# == 1 ]]; then
    open -n -W "${options[@]}" "$app"
    grep '^QA_SHIELD ' "$dir/out"
    grep -q '^QA_SHIELD phase=5 protection=Some(false) colored=[1-9]' "$dir/out"
elif [[ $# == 3 && "$2" == --paid-audio && "${MC_QA_PAID:-}" == fixture-only && ! -t 0 ]]; then
    case "$3" in player|device|mixdown) ;; *) exit 2 ;; esac
    mkfifo -m 600 "$dir/pair"
    trap 'unlink "$dir/pair"' EXIT
    # Limit the time the writer will wait if Launch Services fails to open the FIFO.
    open -n -W "${options[@]}" --env MC_QA_PAID=fixture-only --env "MC_QA_TAP=$3" \
        --stdin "$dir/pair" "$app" --args --paid-audio &
    pid=$!
    python3 -c 'import signal,sys
signal.alarm(15)
data=sys.stdin.buffer.read(32769)
with open(sys.argv[1],"wb") as output:
    if not 0 < len(data) <= 32768: sys.exit(2)
    output.write(data)' "$dir/pair"
    wait "$pid"
    grep '^QA_' "$dir/out"
    grep -q '^QA_RESULT success=true manual=false ' "$dir/out"
else
    echo "Choose an offline run or explicitly authorize fixture-only paid audio." >&2
    exit 2
fi
