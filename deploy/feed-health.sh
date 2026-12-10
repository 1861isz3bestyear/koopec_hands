#!/bin/bash
set -euo pipefail

systemctl is-active --quiet koopec.service || { echo "koopec.service is inactive" >&2; exit 1; }
age=$(sqlite3 -readonly -cmd '.timeout 5000' /var/lib/koopec/oscillators.sqlite "
    SELECT CAST(strftime('%s','now') AS INTEGER) - MAX(end_second)
    FROM oscillator_samples
    WHERE exchange='binance' AND symbol='BTCUSDT'
      AND frame_seconds=300 AND indicator='book_imbalance';")
[[ -n $age ]] || { echo "No closed BTCUSDT five-minute bar" >&2; exit 1; }
echo "Latest closed BTCUSDT five-minute bar is $age seconds old"
(( age >= 0 && age <= 600 ))
