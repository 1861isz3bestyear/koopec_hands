#!/bin/bash
# Run from a trusted checkout as the account that will build Koopec.
set -euo pipefail

cd "$(dirname "$0")/.."
source /etc/os-release
if [[ $ID != debian || ( $VERSION_ID != 11 && $VERSION_ID != 12 ) || $(cat /proc/1/comm) != systemd ]]; then
    echo "Setup requires Debian 11 or 12 running systemd" >&2
    exit 1
fi
if (( EUID == 0 )); then
    echo "Run setup as your deployment user. Use exit to leave a sudo -i shell." >&2
    exit 1
fi

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
apt_options=()
if [[ $VERSION_ID == 11 ]]; then
    # Bullseye packages have moved to Debian's signed archive.
    printf '%s\n' 'deb https://archive.debian.org/debian bullseye main' \
        'deb https://archive.debian.org/debian-security bullseye-security main' > "$work/bullseye.list"
    apt_options=(-o "Dir::Etc::sourcelist=$work/bullseye.list" -o Dir::Etc::sourceparts=-)
fi

sudo apt-get "${apt_options[@]}" -o APT::Update::Error-Mode=any update
sudo apt-get "${apt_options[@]}" install -y --no-install-recommends \
    build-essential ca-certificates curl git sqlite3 sudo util-linux

if [[ ! -x $HOME/.cargo/bin/rustup ]] && ! command -v rustup >/dev/null; then
    curl -fsSLo "$work/rustup-init.sh" https://sh.rustup.rs
    sh "$work/rustup-init.sh" -y --default-toolchain none
fi

# Bind the command to this dedicated checkout, including paths containing spaces.
printf '#!/bin/bash\nset -e\ncd -- %q\nexec bash deploy/from-source.sh\n' "$(pwd -P)" > "$work/koopec-deploy"
sudo install -D -m 0755 "$work/koopec-deploy" /usr/local/bin/koopec-deploy
/usr/local/bin/koopec-deploy
