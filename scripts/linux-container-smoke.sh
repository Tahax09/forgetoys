#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Builds the measurement host in a disposable Ubuntu 24.04 container and drives the real
# WebKitGTK dashboard under Xvfb (X11). Container evidence only: no desktop session, portal,
# compositor or assistive technology. Verification-only while the GLib advisory gate is open.
# Requires Docker and a prebuilt apps/desktop/dist (npm run build).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
test -f apps/desktop/dist/index.html || { echo "build the frontend first" >&2; exit 1; }
image=${LDU_LINUX_IMAGE:-ubuntu:24.04}
docker run --rm --mount "type=bind,source=$PWD,target=/src,readonly" \
  --mount type=volume,source=ldu-linux-cargo,target=/cache "$image" bash -euo pipefail -c '
  export DEBIAN_FRONTEND=noninteractive CARGO_HOME=/cache/cargo RUSTUP_HOME=/cache/rustup PATH=/cache/cargo/bin:$PATH
  apt-get update -qq
  apt-get install -y -qq --no-install-recommends ca-certificates curl build-essential pkg-config \
    libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev xvfb xauth python3 dbus-x11 >/dev/null
  command -v rustup >/dev/null || curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.100.0 >/dev/null
  dpkg-query -W -f="\${Package} \${Version}\n" libwebkit2gtk-4.1-0 libgtk-3-0
  mkdir -p /work && cd /work
  tar -C /src --exclude=./target --exclude=./apps/desktop/node_modules --exclude=./.git -cf - . | tar -xf -
  CARGO_TARGET_DIR=/cache/target cargo build -p forgetoys-desktop --release --locked --features measurement
  cargo test --workspace --locked --target-dir /cache/target
  # The WebKit sandbox needs user namespaces that this disposable container does not grant.
  export WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1 XDG_SESSION_TYPE=x11 NO_AT_BRIDGE=1
  dbus-run-session -- xvfb-run -a -s "-screen 0 1280x800x24" python3 scripts/verify-macos-webview.py /cache/target/release/forgetoys
'
