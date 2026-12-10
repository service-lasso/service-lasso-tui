#!/usr/bin/env bash
# Build one release target exactly as the stable release workflow does.
set -euo pipefail
if [ "$#" -ne 3 ]; then
  echo "usage: $0 <goos> <goarch> <output>" >&2
  exit 2
fi
goos="$1"
goarch="$2"
output="$3"
: "${RELEASE_VERSION:?RELEASE_VERSION is required}"
: "${RELEASE_SHA:?RELEASE_SHA is required}"
export GOFLAGS=""
export GOWORK="off"
CGO_ENABLED=0 GOOS="$goos" GOARCH="$goarch" go build -mod=readonly -buildvcs=true -trimpath -ldflags="-s -w -X main.releaseVersion=$RELEASE_VERSION -X main.releaseCommit=$RELEASE_SHA" -o "$output" ./cmd/service-lasso-tui
test -s "$output"
