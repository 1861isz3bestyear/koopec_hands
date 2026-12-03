use calculus::oscillators::{Rsi, wilder_rsi::WilderRsi};

fn seed(step: f64) -> (WilderRsi, f64) {
    let mut rsi = WilderRsi::default();
    for index in 0..25 {
        assert_eq!(rsi.update(f64::from(index) * step), None);
    }
    let first = rsi.update(25.0 * step).unwrap().value();
    (rsi, first)
}

#[test]
fn test_update_25_gains_then_equal_loss() {
    let step = 1.0 / 32.0;
    let (mut rsi, first) = seed(step);
    assert_eq!(first, 100.0);
    // After one reversal the smoothed gain:loss ratio is 24:1.
    assert!((rsi.update(24.0 * step).unwrap().value() - 96.0).abs() < 1e-10);
}

#[test]
fn test_update_25_losses_then_equal_gain() {
    let step = -1.0 / 32.0;
    let (mut rsi, first) = seed(step);
    assert_eq!(first, 0.0);
    assert!((rsi.update(24.0 * step).unwrap().value() - 4.0).abs() < 1e-10);
}

#[test]
fn test_update_25_flat_changes_then_flat() {
    let (mut rsi, first) = seed(0.0);
    assert_eq!(first, 50.0);
    assert_eq!(rsi.update(0.0).map(Rsi::value), Some(50.0));
}

#[test]
fn test_update_mixed_seed_15_gains_and_10_losses() {
    let mut rsi = WilderRsi::default();
    let mut mean = 0.0;
    assert_eq!(rsi.update(mean), None);
    for change in 1..=25 {
        mean += if change <= 15 { 0.03125 } else { -0.03125 };
        let reading = rsi.update(mean).map(Rsi::value);
        assert_eq!(reading, (change == 25).then_some(60.0));
    }
}
