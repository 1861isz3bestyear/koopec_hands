"""Independent SQLite inspection for process-level tests."""

from contextlib import closing
import sqlite3


class OscillatorDatabase:
    def __init__(self, path):
        self.path = path

    def _connect(self, mode="ro"):
        return sqlite3.connect(f"{self.path.resolve().as_uri()}?mode={mode}", uri=True)

    def journal_mode(self):
        with closing(self._connect()) as db:
            return db.execute("PRAGMA journal_mode").fetchone()[0]

    def sample_count(self):
        with closing(self._connect()) as db:
            return db.execute("SELECT COUNT(*) FROM oscillator_samples").fetchone()[0]

    def insert_sample(self, row):
        with closing(self._connect("rw")) as db:
            db.execute(
                """INSERT INTO oscillator_samples
                   (exchange, symbol, frame_seconds, indicator, end_second, mean, rsi)
                   VALUES (?, ?, ?, ?, ?, ?, ?)""",
                row,
            )
            db.commit()

    def samples(self):
        with closing(self._connect()) as db:
            return db.execute(
                """SELECT exchange, symbol, frame_seconds, indicator, end_second, mean, rsi
                   FROM oscillator_samples
                   ORDER BY exchange, symbol, frame_seconds, indicator, end_second"""
            ).fetchall()

    def integrity_result(self):
        with closing(self._connect()) as db:
            return [row[0] for row in db.execute("PRAGMA integrity_check")]
