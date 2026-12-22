use super::*;

fn cutoff() -> ParamDescriptor {
    ParamDescriptor::continuous(
        1,
        "Cutoff",
        (20.0, 20_000.0),
        2_000.0,
        ParamUnit::Hertz,
        ParamCurve::Logarithmic,
    )
}

#[test]
fn logarithmic_knobs_split_the_range_by_ratio() {
    let param = cutoff();
    assert!((param.from_normalized(0.5) - 632.455).abs() < 0.01);
    assert!((param.to_normalized(632.455_532) - 0.5).abs() < 1e-6);
    assert_eq!(param.from_normalized(0.0), 20.0);
    assert_eq!(param.from_normalized(2.0), 20_000.0);
}

#[test]
fn values_are_clamped_and_choices_rounded() {
    let wave = ParamDescriptor::choice(0, "Wave", &["Saw", "Square", "Sine"], 0);
    assert_eq!(wave.clamp(1.4), 1.0);
    assert_eq!(wave.clamp(9.0), 2.0);
    assert_eq!(wave.clamp(f64::NAN), 0.0);
    assert_eq!(wave.format(2.0), "Sine");
    assert_eq!(wave.to_normalized(1.0), 0.5);
}

#[test]
fn slow_rates_keep_their_decimals() {
    let rate = ParamDescriptor::continuous(
        1,
        "Rate",
        (0.05, 20.0),
        0.4,
        ParamUnit::Hertz,
        ParamCurve::Logarithmic,
    );
    assert_eq!(rate.format(0.4), "0.40 Hz");
    assert_eq!(rate.format(12.0), "12 Hz");
}

#[test]
fn formats_follow_the_unit() {
    assert_eq!(cutoff().format(440.0), "440 Hz");
    assert_eq!(cutoff().format(2_500.0), "2.50 kHz");
    let gain = ParamDescriptor::continuous(
        2,
        "Gain",
        (-120.0, 6.0),
        0.0,
        ParamUnit::Decibels,
        ParamCurve::Linear,
    );
    assert_eq!(gain.format(-6.0), "-6.0 dB");
    assert_eq!(gain.format(-120.0), "-inf dB");
    let mix = ParamDescriptor::continuous(
        3,
        "Mix",
        (0.0, 1.0),
        0.5,
        ParamUnit::Percent,
        ParamCurve::Linear,
    );
    assert_eq!(mix.format(0.35), "35%");
    let time = ParamDescriptor::continuous(
        4,
        "Time",
        (1.0, 2_000.0),
        250.0,
        ParamUnit::Milliseconds,
        ParamCurve::Logarithmic,
    );
    assert_eq!(time.format(1.5), "1.5 ms");
    assert_eq!(time.format(250.0), "250 ms");
    assert_eq!(time.format(1_500.0), "1.50 s");
}
