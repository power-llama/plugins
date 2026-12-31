//! Lowers what is loud, to hear what is quiet without being deafened.

use effect::Effect;

/// In seconds: how fast it follows a sound that gets louder, then quieter.
const ATTACK: f32 = 0.005;
const RELEASE: f32 = 0.2;

pub struct Compressor {
    channels: usize,
    /// What is left of the difference after a frame.
    attack: f32,
    release: f32,
    /// In decibels.
    threshold: f32,
    ratio: f32,
    gain: f32,
    level: f32,
}

impl Compressor {
    pub fn new(rate: u32, channels: usize) -> Self {
        let after = |seconds: f32| (-1.0 / (seconds * rate as f32)).exp();
        Self {
            channels,
            attack: after(ATTACK),
            release: after(RELEASE),
            threshold: 0.0,
            ratio: 1.0,
            gain: 0.0,
            level: 0.0,
        }
    }
}

impl Effect for Compressor {
    fn set(&mut self, number: usize, value: f32) {
        match number {
            0 => self.threshold = value,
            1 => self.ratio = value.max(1.0),
            _ => self.gain = value,
        }
    }

    fn process(&mut self, samples: &mut [f32]) {
        let threshold = 10_f32.powf(self.threshold / 20.0);
        let gain = 10_f32.powf(self.gain / 20.0);
        let slope = 1.0 / self.ratio - 1.0;
        // The same for all the channels, or the sound would move from side to side.
        for frame in samples.chunks_exact_mut(self.channels) {
            let peak = frame.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
            let left = if peak > self.level {
                self.attack
            } else {
                self.release
            };
            self.level = effect::audible(peak + (self.level - peak) * left);
            let mut change = gain;
            if self.level > threshold {
                change *= (self.level / threshold).powf(slope);
            }
            // A sudden sound comes before it is measured.
            if peak * change > 1.0 {
                change = 1.0 / peak;
            }
            frame.iter_mut().for_each(|sample| *sample *= change);
        }
    }

    fn reset(&mut self) {
        self.level = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The loudest sample at the end of a second at `level`.
    fn after(level: f32, gain: f32) -> f32 {
        let mut compressor = Compressor::new(44100, 2);
        for (number, value) in [-20.0, 4.0, gain].into_iter().enumerate() {
            compressor.set(number, value);
        }
        let mut sound: Vec<f32> = (0..88200)
            .map(|i| if i / 100 % 2 == 0 { level } else { -level })
            .collect();
        compressor.process(&mut sound);
        assert!(sound.iter().all(|sample| sample.abs() <= 1.0));
        sound[80000..].iter().fold(0.0, |max, s| max.max(s.abs()))
    }

    #[test]
    fn lowers_what_is_loud() {
        // 20 dB above the threshold become 5.
        let loud = after(1.0, 0.0);
        assert!((loud - 0.178).abs() < 0.005, "{loud}");
        assert_eq!(after(0.05, 0.0), 0.05);
    }

    #[test]
    fn never_goes_too_far() {
        assert!(after(1.0, 24.0) <= 1.0);
        let quiet = after(0.05, 6.0);
        assert!((quiet - 0.0998).abs() < 0.001, "{quiet}");
    }
}
