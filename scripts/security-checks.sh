#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1
root=$(pwd)
output=${1:-"$root/artifacts"}
mkdir -p "$output" || exit 1

osv='ghcr.io/google/osv-scanner@sha256:4f3b7e2c64b9d38a5febc5a7e4a3dfef1d1362f726dea7a2ef4762b46469fcd0'
gitleaks='zricethezav/gitleaks@sha256:c00b6bd0aeb3071cbcb79009cb16a60dd9e0a7c60e2be9ab65d25e6bc8abbb7f'
syft='anchore/syft@sha256:e97e20b6e6d1699c60296b66ab337941724f9bd06ac279d893eda89601fc4b2a'
scan_input=$(mktemp -d)
trap 'rm -rf -- "$scan_input"' EXIT
mkdir -p "$scan_input/apps/desktop" || exit 1
cp Cargo.lock "$scan_input/" || exit 1
cp apps/desktop/package-lock.json "$scan_input/apps/desktop/" || exit 1

# Local tools are preferred (Homebrew: osv-scanner, syft, gitleaks; cargo install cargo-deny).
# The pinned container images are a fallback when a tool is missing and Docker is running.
have() { command -v "$1" > /dev/null 2>&1; }
result=0
if have osv-scanner; then
  osv-scanner scan source --lockfile="$scan_input/Cargo.lock" --lockfile="$scan_input/apps/desktop/package-lock.json" || result=1
else
  docker run --rm --mount "type=bind,source=$scan_input,target=/scan-input,readonly" "$osv" scan source --lockfile=/scan-input/Cargo.lock --lockfile=/scan-input/apps/desktop/package-lock.json || result=1
fi
cargo deny --locked check --hide-inclusion-graph advisories licenses bans sources || result=1
node scripts/check-npm-licenses.mjs || result=1
bash scripts/check-dependency-boundaries.sh || result=1
if have gitleaks; then
  gitleaks git --redact --no-banner "$root" || result=1
else
  docker run --rm --network none --env GIT_CONFIG_COUNT=1 --env GIT_CONFIG_KEY_0=safe.directory --env GIT_CONFIG_VALUE_0=/source --mount "type=bind,source=$root,target=/source,readonly" "$gitleaks" git --redact --no-banner /source || result=1
fi
if have syft; then
  syft scan "dir:$scan_input" -o spdx-json > "$output/source.spdx.json" || result=1
else
  docker run --rm --network none --mount "type=bind,source=$scan_input,target=/source,readonly" "$syft" scan dir:/source -o spdx-json > "$output/source.spdx.json" || result=1
fi
exit "$result"
