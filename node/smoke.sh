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
