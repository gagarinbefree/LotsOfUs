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
if [[ ${1:-} == --suite ]]; then
    shift
    for nodes in 10 100 1000; do
        run_simulation --nodes "$nodes" "$@"
    done
else
    run_simulation "$@"
fi
