#!/usr/bin/env bash
# Runs a cargo command once this machine has a free build slot, so parallel
# sessions queue for the CPU and memory instead of fighting over them.
#
#   scripts/cargo-slot.sh test -p studio-engine
#
# FEATHERDAW_CARGO_SLOTS  Commands that may run at once. Defaults to 2. Use the
#                         same value in every session.
# FEATHERDAW_SLOT_DIR     Folder with the lock files, shared by every checkout.
set -euo pipefail

if (($# == 0)); then
    echo "usage: $0 <cargo arguments>" >&2
    exit 2
fi

slots=${FEATHERDAW_CARGO_SLOTS:-2}
if [[ ! $slots =~ ^[1-9][0-9]*$ ]]; then
    echo "FEATHERDAW_CARGO_SLOTS must be a whole number above 0, not '$slots'" >&2
    exit 2
fi
directory=${FEATHERDAW_SLOT_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/featherdaw/cargo-slots}
poll_seconds=2
report_seconds=60

# The kernel drops these locks when the holder exits, even after a crash, so
# there is no stale lock to clean up.
try_lock() {
    if command -v flock >/dev/null; then
        flock -n 9
    else
        lockf -s -t 0 9
    fi
}

if ! command -v flock >/dev/null && ! command -v lockf >/dev/null; then
    echo "cargo-slot: needs flock or lockf, running without a slot" >&2
    exec cargo "$@"
fi

mkdir -p -- "$directory"
waited=0
slot=
while [[ -z $slot ]]; do
    for ((candidate = 1; candidate <= slots; candidate++)); do
        exec 9>>"$directory/$candidate.lock"
        if try_lock; then
            slot=$candidate
            break
        fi
    done
    if [[ -z $slot ]]; then
        if ((waited % report_seconds == 0)); then
            echo "cargo-slot: all $slots slots busy, waited ${waited}s" >&2
        fi
        sleep "$poll_seconds"
        waited=$((waited + poll_seconds))
    fi
done

# Each slot gets an equal share of the cores, for rustc and for the tests.
share=$(($(getconf _NPROCESSORS_ONLN) / slots))
if ((share < 1)); then share=1; fi
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-$share}
export RUST_TEST_THREADS=${RUST_TEST_THREADS:-$share}

echo "cargo-slot: slot $slot of $slots after ${waited}s, $CARGO_BUILD_JOBS jobs" >&2
# This shell holds the lock. Cargo does not inherit it, so a process that
# outlives the command cannot keep the slot.
status=0
nice -n 10 cargo "$@" 9>&- || status=$?
exit "$status"
