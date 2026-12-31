//! The echoes of a room: loops of several lengths that feed themselves, then filters that blur their
//! echoes. This is the well-known way of Schroeder and Moorer.

use effect::{Effect, audible};

/// In samples at 44100 Hz: they have no common divisor, for the echoes not to fall together.
const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const PASSES: [usize; 4] = [556, 441, 341, 225];
/// Added for each channel: they do not sound the same.
const SPREAD: usize = 23;
/// All the loops together would be far too loud.
const INPUT: f32 = 0.03;

/// The sound as it was some time ago.
struct Line {
    samples: Vec<f32>,
    at: usize,
}

impl Line {
    fn new(length: usize, channel: usize, rate: u32) -> Self {
        let length = (length + SPREAD * channel) as u64 * u64::from(rate) / 44100;
        Self {
            samples: vec![0.0; length.max(1) as usize],
            at: 0,
        }
    }

    fn oldest(&self) -> f32 {
        self.samples[self.at]
    }

    fn push(&mut self, sample: f32) {
        self.samples[self.at] = audible(sample);
        self.at += 1;
        if self.at == self.samples.len() {
            self.at = 0;
        }
    }

    fn reset(&mut self) {
        self.samples.fill(0.0);
    }
}

/// What a channel hears of the room.
struct Side {
    /// Each one with what it keeps of the low sounds.
    combs: Vec<(Line, f32)>,
    passes: Vec<Line>,
}

impl Side {
    fn next(&mut self, input: f32, feedback: f32, damping: f32) -> f32 {
        let mut sum = 0.0;
        for (line, low) in &mut self.combs {
            let sample = line.oldest();
            *low = audible(sample + (*low - sample) * damping);
            line.push(input + *low * feedback);
            sum += sample;
        }
        for line in &mut self.passes {
            let sample = line.oldest();
            line.push(sum + sample * 0.5);
            sum = sample - sum;
        }
        sum
    }
}

pub struct Reverb {
    sides: Vec<Side>,
    feedback: f32,
    damping: f32,
    /// The part of the echoes.
    mix: f32,
}

impl Reverb {
    pub fn new(rate: u32, channels: usize) -> Self {
        let side = |channel| Side {
            combs: COMBS.map(|n| (Line::new(n, channel, rate), 0.0)).into(),
            passes: PASSES.map(|n| Line::new(n, channel, rate)).into(),
        };
        Self {
            sides: (0..channels).map(side).collect(),
            feedback: 0.0,
            damping: 0.0,
            mix: 0.0,
        }
    }
}

impl Effect for Reverb {
    /// All in percent.
    fn set(&mut self, number: usize, value: f32) {
        let part = value / 100.0;
        match number {
            // From 1, the echoes would never end.
            0 => self.feedback = 0.7 + part * 0.28,
            1 => self.damping = part * 0.6,
            _ => self.mix = part,
        }
    }

    fn process(&mut self, samples: &mut [f32]) {
        let channels = self.sides.len();
        for frame in samples.chunks_exact_mut(channels) {
            let input = frame.iter().sum::<f32>() / channels as f32 * INPUT;
            for (sample, side) in frame.iter_mut().zip(&mut self.sides) {
                let echoes = side.next(input, self.feedback, self.damping);
                *sample = *sample * (1.0 - self.mix * 0.5) + echoes * self.mix;
            }
        }
    }

    fn reset(&mut self) {
        for side in &mut self.sides {
            for (line, low) in &mut side.combs {
                line.reset();
                *low = 0.0;
            }
            side.passes.iter_mut().for_each(Line::reset);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reverb(channels: usize) -> Reverb {
        let mut reverb = Reverb::new(44100, channels);
        for (number, value) in [100.0, 50.0, 100.0].into_iter().enumerate() {
            reverb.set(number, value);
        }
        reverb
    }

    fn loudness(samples: &[f32]) -> f32 {
        (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
    }

    #[test]
    fn echoes_fade_out() {
        let mut reverb = reverb(2);
        let mut sound = vec![0.0; 44100 * 2 * 20];
        sound[0] = 1.0;
        reverb.process(&mut sound);
        let second = |n: usize| loudness(&sound[n * 88200..][..88200]);
        assert!(second(0) > second(1) && second(1) > second(3));
        assert!(second(1) > 1e-5, "{}", second(1));
        assert!(second(19) < second(0) / 1000.0);
        // Both sides have some, and not the same.
        let (left, right) = (sound[20000], sound[20001]);
        assert!(left != right);
    }

    #[test]
    fn stays_as_loud_as_the_music() {
        // The largest room, with a loud noise.
        let mut reverb = reverb(2);
        let mut state = 1_u32;
        let mut sound: Vec<f32> = std::iter::repeat_with(|| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state as f32 / u32::MAX as f32 - 0.5
        })
        .take(44100 * 2 * 10)
        .collect();
        let before = loudness(&sound);
        reverb.process(&mut sound);
        let after = loudness(&sound[44100 * 2 * 8..]);
        assert!(
            (0.4..1.6).contains(&(after / before)),
            "{after} from {before}"
        );
    }

    #[test]
    fn forgets_the_sound() {
        let mut reverb = reverb(1);
        reverb.process(&mut [0.5; 5000]);
        reverb.reset();
        let mut silence = [0.0; 5000];
        reverb.process(&mut silence);
        assert!(silence.iter().all(|sample| *sample == 0.0));
    }
}
