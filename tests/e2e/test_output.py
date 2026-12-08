"""Terminal output for startup, exchange outages, and database errors."""

import subprocess


def test_run_empty_directory_before_first_book_update(running):
    with running() as await_output:
        output = await_output(b"\x1b[K")
        assert output.split(b"\x1b[K", 1)[0] == b"\rBTCUSDT --  RSI --  --"


def test_run_exchange_offline_then_retry(running):
    with running() as await_output:
        output = await_output(b"offline:", count=2)
        offline_lines = [line for line in output.split(b"\r") if b"offline:" in line]
        assert all(line.startswith(b"BTCUSDT --  RSI unavailable  offline:") for line in offline_lines)


def test_run_database_path_is_directory(binary, tmp_path):
    (tmp_path / "oscillators.sqlite").mkdir()
    result = subprocess.run([binary], cwd=tmp_path, capture_output=True, timeout=10)
    assert result.returncode != 0
    assert b"database" in result.stderr.lower()
    assert result.stdout == b""
