#!/usr/bin/env bash
# Build the release APK from client/ with no parameters. Return failure immediately
# on source errors or after three attempts at a throttled Gradle dependency.
build_android_release() (
  set -euo pipefail
  local log attempt
  log=$(mktemp) || return 1
  trap 'rm -f "$log"' EXIT
  for attempt in 1 2 3; do
    if flutter build apk --release 2>&1 | tee "$log"; then
      return 0
    fi
    if [[ "$attempt" == 3 ]] || ! grep -Eq 'Could not (GET|HEAD).*Received status code (429|502|503|504) from server' "$log"; then
      return 1
    fi
    echo 'Gradle dependency download temporarily unavailable. Retrying after backoff.'
    sleep "$((30 * attempt))"
  done
)

# Invoking the script directly performs the build. Tests source the function above.
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  build_android_release
fi
