"""Database state after offline operation, abrupt shutdown, and startup recovery."""

import subprocess

from oscillator_db import OscillatorDatabase


def test_run_empty_directory_then_exchange_offline(tmp_path, running):
    with running() as await_output:
        await_output(b"offline:")
        db = OscillatorDatabase(tmp_path / "oscillators.sqlite")
        assert db.journal_mode() == "wal"
        assert db.sample_count() == 0


def test_run_saved_bar_then_process_killed_then_restart(tmp_path, running):
    path = tmp_path / "oscillators.sqlite"
    db = OscillatorDatabase(path)
    row = ("binance", "BTCUSDT", 60, "book_imbalance", 60, 0.25, None)
    with running() as await_output:
        await_output(b"offline:")
        db.insert_sample(row)

    with running() as await_output:
        await_output(b"offline:")
        assert db.samples() == [row]
        assert db.integrity_result() == ["ok"]


def test_run_database_path_is_directory_then_corrected_then_restart(binary, tmp_path, running):
    path = tmp_path / "oscillators.sqlite"
    db = OscillatorDatabase(path)
    path.mkdir()
    subprocess.run([binary], cwd=tmp_path, capture_output=True, timeout=10)
    path.rmdir()
    with running() as await_output:
        await_output(b"offline:")
        assert db.sample_count() == 0
