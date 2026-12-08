"""Database state after offline operation, abrupt shutdown, and startup recovery."""

from contextlib import closing
import sqlite3
import subprocess


def test_run_empty_directory_then_exchange_offline(tmp_path, running):
    with running() as await_output:
        await_output(b"offline:")
        with closing(sqlite3.connect(tmp_path / "oscillators.sqlite")) as db:
            assert db.execute("PRAGMA journal_mode").fetchone() == ("wal",)
            assert db.execute("SELECT COUNT(*) FROM oscillator_samples").fetchone() == (0,)


def test_run_saved_bar_then_process_killed_then_restart(tmp_path, running):
    path = tmp_path / "oscillators.sqlite"
    row = ("binance", "BTCUSDT", 60, "book_imbalance", 60, 0.25, None)
    with running() as await_output:
        await_output(b"offline:")
        with closing(sqlite3.connect(path)) as db:
            db.execute("INSERT INTO oscillator_samples VALUES (?,?,?,?,?,?,?)", row)
            db.commit()

    with running() as await_output:
        await_output(b"offline:")
        with closing(sqlite3.connect(path)) as db:
            assert db.execute("SELECT * FROM oscillator_samples").fetchall() == [row]
            assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)


def test_run_database_path_is_directory_then_corrected_then_restart(binary, tmp_path, running):
    path = tmp_path / "oscillators.sqlite"
    path.mkdir()
    subprocess.run([binary], cwd=tmp_path, capture_output=True, timeout=10)
    path.rmdir()
    with running() as await_output:
        await_output(b"offline:")
        with closing(sqlite3.connect(path)) as db:
            assert db.execute("SELECT COUNT(*) FROM oscillator_samples").fetchone() == (0,)
