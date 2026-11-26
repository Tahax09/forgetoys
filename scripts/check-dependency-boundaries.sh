#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Dependency boundaries: the portable core stays toolkit- and platform-free, and platform
# crates stay on the targets that use them. Uses the locked graph only (no network).
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1
fail=0
check_absent() { # package, target, crate...
  local package=$1 target=$2; shift 2
  local tree
  tree=$(cargo tree --locked --offline -p "$package" -e normal --target "$target" --prefix none --format '{p}' 2>/dev/null | awk '{print $1}' | sort -u)
  for crate in "$@"; do
    if grep -qx "$crate" <<<"$tree"; then
      echo "FAIL: $crate in $package normal graph for $target"; fail=1
    fi
  done
}
check_present() {
  local package=$1 target=$2; shift 2
  local tree
  tree=$(cargo tree --locked --offline -p "$package" -e normal --target "$target" --prefix none --format '{p}' 2>/dev/null | awk '{print $1}' | sort -u)
  for crate in "$@"; do
    grep -qx "$crate" <<<"$tree" || { echo "FAIL: expected $crate in $package graph for $target"; fail=1; }
  done
}
for target in aarch64-apple-darwin x86_64-apple-darwin aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu; do
  check_absent forgetoys-core "$target" tauri wry tao gtk gdk glib gio webkit2gtk global-hotkey objc2 x11rb
done
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  check_absent forgetoys-desktop "$target" gtk gdk glib gio webkit2gtk x11rb
  check_present forgetoys-desktop "$target" global-hotkey
done
for target in aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu; do
  check_absent forgetoys-desktop "$target" objc2-app-kit
  check_present forgetoys-desktop "$target" global-hotkey gio gtk
done
[ "$fail" -eq 0 ] && echo "Dependency boundaries hold for macOS and Linux, ARM64 and x86-64."
exit "$fail"
