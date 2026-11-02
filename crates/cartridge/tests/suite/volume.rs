use cartridge::audio::volume;

#[test]
fn full_volume_is_bit_identical() {
    let mut s = [i16::MIN, -1234, 0, 1234, i16::MAX];
    let before = s;
    volume::apply(&mut s, 100);
    assert_eq!(s, before);
}

#[test]
fn zero_volume_is_silent() {
    let mut s = [i16::MIN, -1234, 4567, i16::MAX];
    volume::apply(&mut s, 0);
    assert_eq!(s, [0, 0, 0, 0]);
}

#[test]
fn a_middle_level_attenuates_without_clipping_or_inverting() {
    let mut s = [i16::MIN, -8000, 8000, i16::MAX];
    volume::apply(&mut s, 50);
    assert!(
        s[0] > i16::MIN && s[0] < 0,
        "negative peak inverted or clipped"
    );
    assert!(
        s[3] < i16::MAX && s[3] > 0,
        "positive peak inverted or clipped"
    );
    assert!(s[2] < 8000 && s[2] > 0);
    assert_eq!(s[1], -s[2], "the curve is not symmetric");
}

#[test]
fn each_step_of_five_is_audible_movement() {
    let mut last = gain_at(0);
    for v in (5..=100).step_by(5) {
        let g = gain_at(v);
        assert!(g > last, "volume {v} was not louder than the step below it");
        last = g;
    }
}

fn gain_at(v: u8) -> f32 {
    volume::gain(v)
}

#[test]
fn a_level_above_the_most_is_clamped_to_the_most() {
    assert_eq!(volume::gain(255), volume::gain(volume::PLAY_MAX));
    assert!(volume::gain(volume::PLAY_MAX) > volume::gain(100));
}

#[test]
fn a_level_over_a_hundred_is_more_gain_and_a_loud_sample_is_eased_not_cut_off() {
    use cartridge::audio::volume::{gain, PLAY_MAX};
    assert!((gain(100) - 1.0).abs() < 1e-6);
    assert!((gain(160) - 2.56).abs() < 1e-4);
    assert_eq!(gain(PLAY_MAX), gain(255), "no more than the most");
    let mut quiet = [1000i16, -1000];
    volume::apply(&mut quiet, 160);
    assert_eq!(quiet, [2560, -2560], "a quiet sound is only made louder");
    let mut loud = [20_000i16, -20_000, 32_000, -32_000, 32_767, -32_768];
    volume::apply(&mut loud, 200);
    for s in loud {
        assert!(s.unsigned_abs() <= 32_768, "{s}");
    }
    // eased: none is cut flat before it has to be, and none passes full scale
    assert!(
        loud[0] > 24_000,
        "a sample past the knee was not louder than it was: {loud:?}"
    );
    assert!(loud[2] >= loud[0], "{loud:?}");
    assert_eq!(loud[1], -loud[0]);
}
