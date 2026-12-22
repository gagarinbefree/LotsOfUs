#!/bin/bash
# Build the isolated snapshot with the system Docker context, leaving Desktop untouched.
set -euo pipefail
umask 077
cd "$(dirname "$0")/.."
version=$(awk -F '"' '/^version = "/ {print $2; exit}' Cargo.toml)
image_id=$(mktemp)
trap 'rm -f -- "$image_id"' EXIT
engine=(docker --context default)
"${engine[@]}" buildx build --load --progress=plain \
    --target simulation --iidfile "$image_id" -t "lotsofus-simulator:$version" -f simulator/Dockerfile .
image=$(cat "$image_id")

# Give each simulation a new private tmpfs for every replica and no host mounts.
# Pass all positional arguments to the simulator and propagate its exit status.
run_simulation() {
    "${engine[@]}" run --rm --pull=never --network none --read-only --cap-drop ALL \
        --security-opt no-new-privileges --pids-limit 64 --memory 1g --ulimit nofile=4096:4096 \
        --tmpfs /tmp:rw,noexec,nosuid,nodev,size=256m,mode=1777 "$image" "$@"
}
# Require a genuine isolation result for the scenario flags in "$@".
# Return failure on Docker errors, leaks, unexpected copies or false convergence.
expect_partition() {
    local report status=0
    report=$(run_simulation --nodes 10 --seed 42 --rounds 2 "$@") || status=$?
    printf '%s\n' "$report"
    [[ $status == 1 ]] &&
        grep -Eq '^phase=partition missing=[1-9][0-9]* unexpected=0 leaks=0$' <<<"$report" &&
        grep -qx 'result=diverged' <<<"$report" || {
            echo "Isolation control failed" >&2
            return 1
        }
}
if [[ ${1:-} == --resilience || ${1:-} == --load ]]; then
    [[ $# == 1 ]] || { echo "Use $1 alone" >&2; exit 2; }
    expect_partition --keep-partition --loss 0
    expect_partition --loss 100
    if [[ $1 == --load ]]; then
        source simulator/load.sh
        run_load
        exit 0
    fi
    for nodes in 10 100 1000; do
        run_simulation --nodes "$nodes" --seed 42 --loss 20 --rounds 48
    done
    echo "resilience=passed"
elif [[ ${1:-} == --suite ]]; then
    shift
    for nodes in 10 100 1000; do
        run_simulation --nodes "$nodes" "$@"
    done
else
    run_simulation "$@"
fi
