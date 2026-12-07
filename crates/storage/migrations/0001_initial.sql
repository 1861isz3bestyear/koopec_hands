CREATE TABLE oscillator_samples (
  exchange TEXT NOT NULL,
  symbol TEXT NOT NULL,
  frame_seconds INTEGER NOT NULL CHECK (frame_seconds > 0),
  indicator TEXT NOT NULL,
  end_second INTEGER NOT NULL,
  mean REAL,
  rsi REAL,
  PRIMARY KEY (exchange, symbol, frame_seconds, indicator, end_second)
);
