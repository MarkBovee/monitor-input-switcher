#!/usr/bin/env bash
# Checks whether this PC can still control the monitor while another input is showing.
# Switches to the other input, samples the reported input, then switches back.
# Usage: MODEL="name from ddcutil detect" probe-input.sh <other-value> <own-value> [seconds]
set -euo pipefail

# No defaults: some monitors cope badly with values they do not know.
: "${MODEL:?set MODEL to the name shown by ddcutil detect}"
OTHER="${1:?give the input value of the other computer, such as 0x11}"
OWN="${2:?give the input value of this computer, such as 0x0f}"
HOLD_SECONDS="${3:-12}"
# ddcutil reads a value without 0x as decimal, which would select a different input.
for value in "$OTHER" "$OWN"; do
    [[ "$value" =~ ^0x[0-9a-fA-F]{2}$ ]] || { echo "Error: write input values as two hex digits, such as 0x0f (got $value)" >&2; exit 1; }
done

# Prints a message with a millisecond timestamp.
log() { printf '%s %s\n' "$(date +%T.%3N)" "$*"; }

# Runs ddcutil against the target monitor with a hard time limit.
ddc() { timeout 5 ddcutil --model "$MODEL" "$@" 2>&1 | tr '\n' ' '; }

# Logs the input the monitor reports.
sample() { log "read=$(ddc --brief getvcp 60 || true)"; }

# Requests this PC's input up to five times; the exit trap runs it even after a failure.
restore() {
    local attempt
    for attempt in 1 2 3 4 5; do
        log "restore attempt $attempt: $(ddc setvcp 60 "$OWN" || true)"
        sleep 2
        sample
        if ddc --brief getvcp 60 | grep -qi "x${OWN#0x}"; then log "restored"; return; fi
    done
    log "NOT RESTORED: use the monitor's own button to select this PC's input"
}

sample
# A wrong own value would make it impossible to switch back.
if ! ddc --brief getvcp 60 | grep -qi "x${OWN#0x}"; then
    log "The monitor does not report $OWN now; show the input of this PC first or correct the value"
    exit 1
fi
trap restore EXIT
log "switching to $OTHER: $(ddc setvcp 60 "$OTHER" || true)"
end=$((SECONDS + HOLD_SECONDS))
while ((SECONDS < end)); do sample; sleep 0.5; done
