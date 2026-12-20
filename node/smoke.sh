#!/usr/bin/env bash
# Build the standalone node and compare two starts with one disposable private volume.
set -euo pipefail
tag="lotsofus-node:local"
docker build -t "$tag" -f node/Dockerfile .
docker run --rm --network none "$tag" --self-test
volume=$(docker volume create)
trap 'docker volume rm "$volume" >/dev/null' EXIT
for pass in 1 2; do
    result=$({ sleep 1; printf 'quit\n'; } | docker run --rm -i --network none -v "$volume:/archive" \
      -v "$PWD/node/example.conf:/node.conf:ro" "$tag" --serve /archive --config /node.conf)
    grep -q '^stopped' <<<"$result"
    id=$(sed -n 's|^listening .*/p2p/||p' <<<"$result" | head -1)
    test -n "$id"
    if [[ $pass = 1 ]]; then previous=$id; else test "$id" = "$previous"; fi
done
echo 'Docker restart verified'
# The dedicated relay starts without joining an archive swarm.
{ sleep 1; printf 'quit\n'; } | docker run --rm -i --network none "$tag" \
    --relay /archive --listen /ip4/127.0.0.1/tcp/0 | grep '^stopped' >/dev/null
echo 'Docker circuit service verified'

# Verify discovery without sending announcements onto the host LAN.
network=$(docker network create --internal "lots-lan-$$")
first=
second=
# Reap only the two disposable participants and this run's private bridge.
# No arguments. Release the test volume even if discovery times out.
cleanup_lan() {
    if [[ -n "$first" ]]; then docker rm -f "$first" >/dev/null; fi
    if [[ -n "$second" ]]; then docker rm -f "$second" >/dev/null; fi
    docker network rm "$network" >/dev/null
    docker volume rm "$volume" >/dev/null
}
trap cleanup_lan EXIT
args=(--serve /archive --listen /ip4/0.0.0.0/tcp/0 --mdns)
first=$(docker run -d --network "$network" "$tag" "${args[@]}")
second=$(docker run -d --network "$network" "$tag" "${args[@]}")
for attempt in {1..60}; do
    if docker logs "$first" 2>/dev/null | grep -q '^synced' &&
       docker logs "$second" 2>/dev/null | grep -q '^synced'; then
        echo 'Docker isolated LAN discovery verified'
        exit 0
    fi
    sleep 1
done
echo 'LAN discovery failed' >&2
exit 1
