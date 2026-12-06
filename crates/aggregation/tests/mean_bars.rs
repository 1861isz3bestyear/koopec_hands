use aggregation::income::{ClosedMeanBar, MeanBars, MeanBarsError, TimeFrame};

#[test]
fn test_observe_second_before_at_and_after_each_frame_boundary() {
    for (frame, end) in [
        (TimeFrame::M1, 60),
        (TimeFrame::M5, 300),
        (TimeFrame::M15, 900),
        (TimeFrame::H1, 3600),
    ] {
        let mut bars = MeanBars::new(frame);
        assert_eq!(bars.observe(end - 1, Some(-0.5)), Ok(None));
        assert_eq!(
            bars.observe(end, Some(1.0)),
            Ok(Some(ClosedMeanBar {
                end_second: end,
                mean: Some(-0.5)
            }))
        );
        assert_eq!(bars.observe(end + 1, Some(0.0)), Ok(None));
        assert_eq!(
            bars.observe(end * 2, None),
            Ok(Some(ClosedMeanBar {
                end_second: end * 2,
                mean: Some(0.5)
            }))
        );
    }
}

#[test]
fn test_observe_duplicate_then_older_then_missing_second() {
    let mut bars = MeanBars::new(TimeFrame::M1);
    bars.observe(30, Some(0.5)).unwrap();
    assert_eq!(bars.observe(30, Some(-1.0)), Ok(None));
    assert_eq!(bars.observe(29, Some(-1.0)), Ok(None));
    assert_eq!(bars.observe(59, None), Ok(None));
    assert_eq!(bars.observe(60, None).unwrap().unwrap().mean, Some(0.5));
}

#[test]
fn test_observe_empty_bar_then_gap_to_second_900() {
    let mut bars = MeanBars::new(TimeFrame::M5);
    bars.observe(299, None).unwrap();
    assert_eq!(
        bars.observe(900, Some(1.0)),
        Ok(Some(ClosedMeanBar {
            end_second: 300,
            mean: None
        }))
    );
}

#[test]
fn test_observe_nonfinite_at_boundary_then_retry_same_second() {
    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut bars = MeanBars::new(TimeFrame::M1);
        bars.observe(59, Some(-0.25)).unwrap();
        assert_eq!(
            bars.observe(60, Some(invalid)),
            Err(MeanBarsError::NonFiniteSample)
        );
        assert_eq!(
            bars.observe(60, Some(0.5)).unwrap().unwrap().mean,
            Some(-0.25)
        );
        assert_eq!(bars.observe(120, None).unwrap().unwrap().mean, Some(0.5));
    }
}

#[test]
fn test_observe_sum_above_f64_max_then_retry_same_second() {
    let mut bars = MeanBars::new(TimeFrame::M1);
    bars.observe(0, Some(f64::MAX)).unwrap();
    assert_eq!(
        bars.observe(1, Some(f64::MAX)),
        Err(MeanBarsError::SumOverflow)
    );
    bars.observe(1, Some(0.0)).unwrap();
    assert_eq!(
        bars.observe(60, None).unwrap().unwrap().mean,
        Some(f64::MAX / 2.0)
    );
}
