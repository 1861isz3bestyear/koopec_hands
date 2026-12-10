#!/bin/bash
# Run as the deployment account, inside its dedicated master checkout.
set -euo pipefail

source /etc/os-release
[[ $ID == debian && ( $VERSION_ID == 11 || $VERSION_ID == 12 ) && $(cat /proc/1/comm) == systemd ]] ||
    { echo "Deployment requires Debian 11 or 12 running systemd" >&2; exit 1; }

exec 9>.git/koopec-deploy.lock
flock -x 9
[[ $(git branch --show-current) == master && -z $(git status --porcelain --ignored) ]] ||
    { echo "Deployment requires a clean, dedicated master checkout" >&2; exit 1; }
git pull --ff-only origin master
revision=$(git rev-parse HEAD)
[[ $revision == "$(git rev-parse FETCH_HEAD)" ]] ||
    { echo "Local master contains unpublished commits" >&2; exit 1; }

export PATH="$HOME/.cargo/bin:$PATH"
# Select the pinned compiler explicitly so rustup skips workspace development tools.
RUSTUP_TOOLCHAIN=$(sed -n 's/^channel = "\([^"]*\)"$/\1/p' rust-toolchain.toml)
[[ -n $RUSTUP_TOOLCHAIN ]] || { echo "Missing pinned Rust channel" >&2; exit 1; }
export RUSTUP_TOOLCHAIN
export RUSTUP_IO_THREADS=1 CARGO_BUILD_JOBS=1
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal
CARGO_TARGET_DIR=$(mktemp -d)
export CARGO_TARGET_DIR
trap 'rm -rf -- "$CARGO_TARGET_DIR"' EXIT
cargo build --locked --release -p server-bot
sudo bash deploy/activate.sh install "$revision" \
    "$CARGO_TARGET_DIR/release/server-bot" deploy/koopec.service

sudo install -D -m 0644 deploy/feed-health.sh /usr/local/lib/koopec/feed-health.sh
sudo install -m 0644 deploy/koopec-feed-health.{service,timer} /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now koopec-feed-health.timer
sudo install -m 0755 deploy/koopec-status /usr/local/bin/koopec-status
