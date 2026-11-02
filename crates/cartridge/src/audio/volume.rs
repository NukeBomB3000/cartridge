/// The most a level can ask for: 100 is the sound as it is, and what is plugged in may ask for more
/// than that (see `App::playback_volume`), up to this, which is 4 times the gain.
pub const PLAY_MAX: u8 = 200;

pub fn gain(volume: u8) -> f32 {
    let v = volume.min(PLAY_MAX) as f32 / 100.0;
    v * v
}

/// Above this a loud sample is eased towards full scale instead of cut off, when the gain made it
/// louder than the sound was.
const KNEE: f32 = 24_000.0;

fn limit(x: f32) -> i16 {
    let a = x.abs();
    if a <= KNEE {
        return x as i16;
    }
    let room = f32::from(i16::MAX) - KNEE;
    let eased = KNEE + room * ((a - KNEE) / room).tanh();
    (eased * x.signum()) as i16
}

pub fn apply(samples: &mut [i16], volume: u8) {
    match volume.min(PLAY_MAX) {
        100 => {}
        0 => samples.fill(0),
        v => {
            let g = gain(v);
            if g > 1.0 {
                for s in samples.iter_mut() {
                    *s = limit(f32::from(*s) * g);
                }
            } else {
                for s in samples.iter_mut() {
                    *s = (f32::from(*s) * g) as i16;
                }
            }
        }
    }
}
