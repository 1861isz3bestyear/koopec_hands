#!/bin/bash
set -euo pipefail

base=/opt/koopec
service=koopec.service
unit_path=/etc/systemd/system/$service

die() {
	echo "$*" >&2
	exit 1
}

[[ $EUID -eq 0 ]] || die "Run this script with sudo"

action=${1:-}
revision=${2:-}
[[ $revision =~ ^([0-9a-f]{40}|[0-9a-f]{64})$ ]] ||
	die "Supply full Git commit ID"

case "$action" in
	install) [[ $# -eq 4 ]] || die "Usage: $0 install COMMIT BINARY UNIT" ;;
	rollback) [[ $# -eq 2 ]] || die "Usage: $0 rollback COMMIT";;
	*) die "Expected install or rollback";;
esac

install -d -m 0755 "$base/releases"
exec 9>"$base/deploy.lock"
flock -x 9

release="$base/releases/$revision"
work=$(mktemp -d "$base/.deploy.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT

if [[ $action == install ]]; then
	binary=$3
	unit=$4
	[[ -f $binary && -x $binary && -f $unit ]] ||
		die "Missing compiled executable or systemd unit"

	if [[ -d $release ]]; then
		cmp -s "$binary" "$release/koopec" &&
			cmp -s "$unit" "$release/$service" ||
			die "Different files already installed for $revision"
	else
		install -d -m 0755 "$work/release"
		install -m 0755 "$binary" "$work/release/koopec"
		install -m 0644 "$unit" "$work/release/$service"
		mv -T "$work/release" "$release"
	fi
fi

[[ -x $release/koopec && -f $release/$service ]] ||
	die "Incomplete or unknown release: $revision"

selected="releases/$revision"
previous=$(readlink "$base/current" || true)

select_release() {
	ln -s "$1" "$work/next"
	mv -Tf "$work/next" "$base/current"
}

start_selected() {
	install -m 0644 "$base/current/$service" "$unit_path" || return 1
	systemctl daemon-reload || return 1
	systemctl reset-failed "$service" || true
	systemctl restart "$service" || return 1

	local pid
	pid=$(systemctl show -p MainPID --value "$service") || return 1
	[[ $pid =~ ^[1-9][0-9]*$ ]] || return 1
	sleep 7
	systemctl is-active --quiet "$service" &&
		[[ $(systemctl show -p MainPID --value "$service") == "$pid" ]]
}

# Preserve oscillator's warmup after successful deployment
if [[ $previous == "$selected" ]] &&
	cmp -s "$release/$service" "$unit_path" &&
	systemctl is-active --quiet "$service"; then
	systemctl enable "$service"
	echo "koopec is running $revision"
	exit 0
fi

select_release "$selected"
if start_selected && systemctl enable "$service"; then
	echo "koopec is running $revision"
	exit 0
fi

journalctl -u "$service" -n 25 --no-pager >&2 || true
if [[ -n $previous ]]; then
	select_release "$previous"
	start_selected || die "Activation and recovery failed. Inspect $service"
	die "Activation failed. Restored $previous"
fi

systemctl stop "$service" || true
die "First activation failed. Inspect the journal before retrying"
