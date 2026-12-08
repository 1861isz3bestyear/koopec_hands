"""Process fixtures for the release executable. Run with Binance hosts offline."""

from contextlib import contextmanager
from pathlib import Path
import subprocess
import time

import pytest


@pytest.fixture(scope="session")
def binary():
    executable = Path(__file__).resolve().parents[2] / "target/release/server-bot"
    if not executable.is_file():
        pytest.fail("Build the executable with cargo build --release -p server-bot")
    return executable


@pytest.fixture
def running(binary, tmp_path):
    @contextmanager
    def start():
        log = tmp_path / "monitor.log"
        with log.open("wb") as stream:
            process = subprocess.Popen(
                [binary], cwd=tmp_path, stdout=stream, stderr=subprocess.STDOUT
            )
            try:
                def await_output(marker, count=1):
                    deadline = time.monotonic() + 20
                    while time.monotonic() < deadline:
                        output = log.read_bytes()
                        assert process.poll() is None, output
                        if output.count(marker) >= count:
                            return output
                        time.sleep(0.05)
                    pytest.fail(f"Timed out waiting for {marker!r} x {count}: {output!r}")

                yield await_output
            finally:
                process.kill()
                process.wait(timeout=5)

    return start
