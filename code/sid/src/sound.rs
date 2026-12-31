//! The sound chip, and its sound at the rate of the program: the chip gives a value at each cycle, a million times
//! in a second.

use std::f64::consts::PI;
use std::rc::Rc;

use decoder::RATE;
use resid::ChipModel;
use resid::synth::Synth;

use crate::file::Model;

/// Heard as they are, in hertz. The filter then falls until `STOP`, whose echo is above them.
const PASS: f64 = 20_000.0;
const STOP: f64 = RATE as f64 - PASS;
/// What is left above, in decibels.
const REJECTION: f64 = 90.0;
/// Places between two cycles where the filter is known.
const PHASES: usize = 32;

/// A low-pass filter, for sounds at one value for each cycle.
pub struct Filter {
    /// Cycles that it takes.
    pub length: usize,
    /// `length` values for each phase, and those of the first one a cycle later.
    values: Vec<f32>,
    /// Cycles between two frames.
    pub step: f64,
}

/// The modified Bessel function of order zero.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..40 {
        term *= (x / 2.0 / f64::from(k)).powi(2);
        sum += term;
    }
    sum
}

impl Filter {
    pub fn new(clock: u32) -> Self {
        let clock = f64::from(clock);
        // The window of Kaiser.
        let beta = 0.1102 * (REJECTION - 8.7);
        let width = 2.0 * PI * (STOP - PASS) / clock;
        let length = ((REJECTION - 8.0) / (2.285 * width)).ceil() as usize | 1;
        let half = (length / 2) as f64;
        let cutoff = (PASS + STOP) / clock;
        let mut values = Vec::with_capacity((PHASES + 1) * length);
        for phase in 0..=PHASES {
            let start = values.len();
            for k in 0..length {
                let x = k as f64 - half - phase as f64 / PHASES as f64;
                let place = (1.0 - (x / (half + 1.0)).powi(2)).max(0.0);
                let window = bessel(beta * place.sqrt()) / bessel(beta);
                let angle = PI * cutoff * x;
                let sinc = if angle == 0.0 {
                    1.0
                } else {
                    angle.sin() / angle
                };
                values.push(cutoff * sinc * window);
            }
            let sum: f64 = values[start..].iter().sum();
            values[start..].iter_mut().for_each(|value| *value /= sum);
        }
        Self {
            length,
            values: values.into_iter().map(|value| value as f32).collect(),
            step: clock / f64::from(RATE),
        }
    }

    /// `last`: the last `length` values. The result is `before` the last one, in parts of a cycle.
    fn apply(&self, last: &[f32], before: f64) -> f32 {
        let place = before * PHASES as f64;
        let phase = (place as usize).min(PHASES - 1);
        let part = (place - phase as f64) as f32;
        let row = |phase: usize| &self.values[phase * self.length..][..self.length];
        let rows = row(phase).iter().zip(row(phase + 1));
        let values = last.iter().rev().zip(rows);
        values
            .map(|(value, (near, far))| value * (near + (far - near) * part))
            .sum()
    }
}

#[derive(Clone)]
pub struct Chip {
    pub address: u16,
    synth: Synth,
    /// Reading most of its registers gives what was written last.
    written: u8,
}

/// What makes frames of the values of a chip.
pub struct Sampler {
    filter: Rc<Filter>,
    /// Twice, for the last ones to always follow each other.
    ring: Vec<f32>,
    at: usize,
    /// Cycles until the next frame.
    left: f64,
}

impl Sampler {
    pub fn new(filter: Rc<Filter>) -> Self {
        Self {
            ring: vec![0.0; 2 * filter.length],
            at: 0,
            left: filter.step,
            filter,
        }
    }

    pub fn filter_length(&self) -> usize {
        self.filter.length
    }

    pub fn clear(&mut self) {
        self.ring.fill(0.0);
    }

    pub fn set_left(&mut self, cycles: f64) {
        self.left = cycles;
    }

    fn keep(&mut self, value: f32) {
        self.ring[self.at] = value;
        self.ring[self.at + self.filter.length] = value;
        self.at = (self.at + 1) % self.filter.length;
    }

    fn push(&mut self, value: f32) -> Option<f32> {
        self.keep(value);
        self.left -= 1.0;
        // Rounding must not move a frame that comes exactly there.
        if self.left > 1e-6 {
            return None;
        }
        let last = &self.ring[self.at..][..self.filter.length];
        let frame = self.filter.apply(last, -self.left);
        self.left += self.filter.step;
        Some(frame)
    }
}

/// What to do with the sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Play,
    /// The next frames need what comes before them.
    Prepare,
    Skip,
}

impl Chip {
    pub fn new(chip: crate::file::Chip) -> Self {
        let model = match chip.model {
            Model::Mos6581 => ChipModel::Mos6581,
            Model::Mos8580 => ChipModel::Mos8580,
        };
        Self {
            address: chip.address,
            synth: Synth::new(model),
            written: 0,
        }
    }

    pub fn read(&self, address: u16) -> u8 {
        self.synth.read(address as u8 & 31, self.written)
    }

    pub fn write(&mut self, address: u16, value: u8) {
        self.written = value;
        self.synth.write(address as u8 & 31, value);
    }

    pub fn run(&mut self, cycles: u32, mode: Mode, sampler: &mut Sampler, frames: &mut Vec<f32>) {
        if mode == Mode::Skip {
            if cycles > 0 {
                self.synth.clock_delta(cycles);
            }
            return;
        }
        for _ in 0..cycles {
            self.synth.clock();
            let value = f32::from(self.synth.output()) / 32_768.0;
            if mode == Mode::Prepare {
                sampler.keep(value);
            } else {
                frames.extend(sampler.push(value));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOCK: f64 = 985_248.0;

    /// A pure sound, and what the filter makes of it.
    fn filtered(hertz: f64) -> Vec<f32> {
        let mut sampler = Sampler::new(Rc::new(Filter::new(CLOCK as u32)));
        let values = (1..=100_000).map(|n| (2.0 * PI * hertz * f64::from(n) / CLOCK).sin());
        values.filter_map(|v| sampler.push(v as f32)).collect()
    }

    #[test]
    fn keeps_what_is_heard_and_nothing_else() {
        for hertz in [50.0, 1000.0, 15_000.0, 19_000.0] {
            let delay = (Filter::new(CLOCK as u32).length / 2) as f64 / CLOCK;
            let frames = filtered(hertz);
            assert_eq!(frames.len(), 4871);
            for (n, frame) in frames.iter().enumerate().skip(100) {
                let time = (n + 1) as f64 / f64::from(RATE) - delay;
                let wanted = (2.0 * PI * hertz * time).sin();
                let error = (f64::from(*frame) - wanted).abs();
                assert!(error < 0.001, "{hertz} Hz, frame {n}: {error}");
            }
        }
        for hertz in [28_500.0, 47_000.0, 200_000.0] {
            let frames = filtered(hertz);
            let loudest = frames[100..]
                .iter()
                .fold(0.0_f32, |max, f| max.max(f.abs()));
            assert!(loudest < 0.0002, "{hertz} Hz: {loudest}");
        }
    }
}
