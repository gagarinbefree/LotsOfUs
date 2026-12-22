#!/bin/bash
# Check the load report gate with synthetic text only. No Docker or network access.
set -euo pipefail
cd "$(dirname "$0")/../.."
source simulator/load.sh
sample='scenario=1 nodes=10 seed=42 loss=20 rounds=64 keep_partition=false start_utc=1727999995
phase=partition missing=45 unexpected=0 leaks=0
round=1 copies=65 missing=1 unexpected=0
round=2 copies=66 missing=0 unexpected=0
virtual_ms=20000 sent=50 lost=10 blocked=3 duplicated=2 reordered=1 stale=0 timeouts=0 expired=1 bytes=4096
result=converged'
check_report 10 42 20 66 "$sample"
for bad in 'nodes=10/nodes=100' 'seed=42/seed=7' 'loss=20/loss=0' 'copies=66/copies=65' \
    'leaks=0/leaks=1' 'missing=45/missing=0' 'missing=0/missing=1' 'unexpected=0/unexpected=1' \
    'converged/diverged' 'bytes=4096/bytes=0'; do
    if check_report 10 42 20 66 "${sample/${bad%/*}/${bad#*/}}"; then
        echo "Accepted invalid load report ($bad)" >&2
        exit 1
    fi
done
# Accept the eight fixed command arguments in "$@" and return canned text.
# Record each request in trace, optionally failing or changing the second replay.
run_simulation() {
    local text="$sample"
    [[ $# == 8 && $1 == --nodes && $3 == --seed && $5 == --loss && $7 == --rounds && $8 == 64 ]] || return 2
    case "$2" in
        10) ;;
        100) text=${text/copies=66/copies=627} ;;
        1000) text=${text/copies=66/copies=6250} ;;
        *) return 2 ;;
    esac
    case "$4/$6" in
        7/0|42/20|2026/35) ;;
        *) return 2 ;;
    esac
    echo "$2 $4 $6" >> "$trace"
    text=${text/nodes=10/nodes=$2}
    text=${text/seed=42/seed=$4}
    text=${text/loss=20/loss=$6}
    if [[ $mode == failure && $2 == 100 ]]; then return 125; fi
    if [[ $mode == changed && $(grep -cx '100 42 20' "$trace") == 2 ]]; then
        text=${text/bytes=4096/bytes=4097}
    fi
    printf '%s\n' "$text"
}

trace=$(mktemp)
trap 'rm -f -- "$trace"' EXIT
mode=valid
summary=$(run_load)
[[ $(grep -c '^replay=matched' <<<"$summary") == 3 && ${summary##*$'\n'} == load=passed ]]
[[ $(wc -l < "$trace") -eq 12 ]]
for size in 10 100 1000; do
    [[ $(grep -cx "$size 7 0" "$trace") == 1 ]]
    [[ $(grep -cx "$size 42 20" "$trace") == 2 ]]
    [[ $(grep -cx "$size 2026 35" "$trace") == 1 ]]
done
for mode in changed failure; do
    : > "$trace"
    if run_load >/dev/null 2>&1; then
        echo "Accepted invalid load run ($mode)" >&2
        exit 1
    fi
done
echo "Load report controls passed"
