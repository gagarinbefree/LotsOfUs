#!/usr/bin/env bash
# Test Android build retries without a device, live dependency downloads or actual delays.
set -euo pipefail
cd "$(dirname "$0")"
source ./build-apk.sh

# Record each simulated delay $1 and return immediately.
sleep() {
  printf 'wait %s\n' "$1" >> "$trace"
}

# Accept only the release build arguments in $@. Simulate a transient or permanent failure.
flutter() {
  [[ "$*" == "build apk --release" ]] || return 2
  echo build >> "$trace"
  case "$scenario" in
    recovered)
      if grep -q '^wait' "$trace"; then return 0; fi ;;
    permanent)
      echo 'Compilation failed'
      return 1 ;;
  esac
  echo "Could not GET 'https://repo.maven.apache.org/example'. Received status code 429 from server: Too Many Requests"
  return 1
}

trace=$(mktemp)
trap 'rm -f "$trace"' EXIT
scenario=recovered
build_android_release >/dev/null
test "$(grep -c '^build' "$trace")" = 2
scenario=permanent
: > "$trace"
if build_android_release >/dev/null; then exit 1; fi
test "$(grep -c '^build' "$trace")" = 1
scenario=exhausted
: > "$trace"
if build_android_release >/dev/null; then exit 1; fi
test "$(grep -c '^build' "$trace")" = 3
echo 'Android retries recover, preserve compiler failures and stop at three attempts.'
