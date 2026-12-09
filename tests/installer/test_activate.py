"""Integration tests for a disposable Linux host with systemd and root access."""

import os
from pathlib import Path
import shutil
import subprocess

import pytest


ROOT = Path(__file__).resolve().parents[2]
BASE = Path("/opt/koopec")
SERVICE = "koopec.service"
UNIT = Path("/etc/systemd/system") / SERVICE
STATE = Path("/var/lib/koopec")
PRIVATE_STATE = Path("/var/lib/private/koopec")
FIRST = "a" * 40
SECOND = "b" * 40


def systemctl(*args, check=True):
    return subprocess.run(
        ["systemctl", *args, SERVICE], text=True, capture_output=True, check=check
    )


@pytest.fixture
def binary(tmp_path):
    if not Path("/run/systemd/system").is_dir() or os.geteuid() != 0:
        pytest.skip("Requires a disposable systemd host and root access")
    for path in (BASE, UNIT, STATE, PRIVATE_STATE):
        if path.exists() or path.is_symlink():
            pytest.fail(f"Installer tests require a clean disposable host: {path} exists")
    load_state = systemctl("show", "-p", "LoadState", "--value", check=False)
    assert load_state.stdout.strip() == "not-found", load_state.stderr

    executable = tmp_path / "server-bot"
    executable.write_text("#!/bin/sh\nexec /bin/sleep infinity\n")
    executable.chmod(0o755)
    try:
        yield executable
    finally:
        if UNIT.exists():
            systemctl("disable", "--now")
            UNIT.unlink()
            subprocess.run(["systemctl", "daemon-reload"], check=True)
        if STATE.is_symlink():
            STATE.unlink()
        for directory in (BASE, STATE, PRIVATE_STATE):
            if directory.exists():
                shutil.rmtree(directory)


def activate(action, revision, binary=None, *, success=True):
    args = ["bash", ROOT / "deploy/activate.sh", action, revision]
    if binary is not None:
        args.extend([binary, ROOT / "deploy/koopec.service"])
    result = subprocess.run(args, text=True, capture_output=True)
    assert (result.returncode == 0) == success, result.stdout + result.stderr


def assert_running(revision):
    release = BASE / "releases" / revision
    assert (BASE / "current").resolve(strict=True) == release
    assert UNIT.read_bytes() == (release / SERVICE).read_bytes()
    systemctl("is-active", "--quiet")
    systemctl("is-enabled", "--quiet")


def test_activate_install_then_identical_install_preserves_process(binary):
    activate("install", FIRST, binary)
    assert_running(FIRST)
    pid = systemctl("show", "-p", "MainPID", "--value").stdout.strip()
    assert int(pid) > 0
    activate("install", FIRST, binary)
    assert systemctl("show", "-p", "MainPID", "--value").stdout.strip() == pid


def test_activate_install_then_changed_binary_same_revision(binary):
    activate("install", FIRST, binary)
    binary.write_text("#!/bin/sh\nexit 1\n")
    activate("install", FIRST, binary, success=False)
    assert_running(FIRST)
    assert (BASE / "current/koopec").read_bytes() != binary.read_bytes()


def test_activate_upgrade_then_explicit_rollback(binary):
    activate("install", FIRST, binary)
    activate("install", SECOND, binary)
    assert_running(SECOND)
    activate("rollback", FIRST)
    assert_running(FIRST)


def test_activate_failed_upgrade_restores_previous_release(binary):
    activate("install", FIRST, binary)
    binary.write_text("#!/bin/sh\nexit 1\n")
    activate("install", SECOND, binary, success=False)
    assert_running(FIRST)


def test_activate_failed_first_install_stops_service(binary):
    binary.write_text("#!/bin/sh\nexit 1\n")
    activate("install", FIRST, binary, success=False)
    assert systemctl("is-active", check=False).stdout.strip() == "inactive"


def test_activate_revision_length_39_below_limit(binary):
    activate("install", FIRST[:-1], binary, success=False)
    assert not BASE.exists()
    assert not UNIT.exists()
