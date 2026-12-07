"""Release-process tests. Run with both Binance hosts isolated from the network."""

import contextlib
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest


class OscillatorProcessTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.db = self.root / "oscillators.sqlite"
        self.log = self.root / "monitor.log"

    @contextlib.contextmanager
    def running(self):
        with self.log.open("wb") as output:
            process = subprocess.Popen(
                [BINARY], cwd=self.root, stdout=output, stderr=subprocess.STDOUT
            )
            try:
                yield process
            finally:
                process.kill()
                process.wait(timeout=5)

    def await_output(self, process, marker, count=1):
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            output = self.log.read_bytes()
            self.assertIsNone(process.poll(), output)
            if output.count(marker) >= count:
                return
            time.sleep(0.05)
        self.fail(f"Timed out waiting for {marker!r} x {count}: {output!r}")

    def test_run_empty_directory_then_exchange_offline_then_retry(self):
        with self.running() as process:
            self.await_output(process, b"offline:", count=2)
            self.assertTrue(self.log.read_bytes().startswith(b"\rBTCUSDT --"))
            with contextlib.closing(sqlite3.connect(self.db)) as db:
                self.assertEqual(db.execute("PRAGMA journal_mode").fetchone(), ("wal",))
                self.assertEqual(db.execute("SELECT * FROM oscillator_samples").fetchall(), [])

    def test_run_saved_bar_then_process_killed_then_restart(self):
        row = ("binance", "BTCUSDT", 60, "book_imbalance", 60, 0.25, None)
        with self.running() as process:
            self.await_output(process, b"offline:")
            with contextlib.closing(sqlite3.connect(self.db)) as db:
                db.execute("INSERT INTO oscillator_samples VALUES (?,?,?,?,?,?,?)", row)
                db.commit()

        with self.running() as process:
            self.await_output(process, b"offline:")
            with contextlib.closing(sqlite3.connect(self.db)) as db:
                self.assertEqual(db.execute("SELECT * FROM oscillator_samples").fetchall(), [row])
                self.assertEqual(db.execute("PRAGMA integrity_check").fetchone(), ("ok",))

    def test_run_database_path_is_directory_then_corrected_then_restart(self):
        self.db.mkdir()
        result = subprocess.run(
            [BINARY], cwd=self.root, capture_output=True, timeout=10
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"database", result.stderr.lower())
        self.assertEqual(result.stdout, b"")
        self.db.rmdir()
        with self.running() as process:
            self.await_output(process, b"offline:")
            self.assertTrue(self.db.is_file())


if __name__ == "__main__":
    BINARY = os.path.abspath(sys.argv.pop(1))
    unittest.main(verbosity=2)
