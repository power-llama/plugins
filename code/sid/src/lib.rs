//! SID files: programs for the Commodore 64, whose sound chip plays their music.
//!
//! Copyright (C) 2026 Power Llama. This plugin is free software, under the GNU General Public License, version 3 or
//! later, as the emulation of the sound chip that it contains: see `plugins/sid/LICENSE`.

mod chips;
mod file;
mod machine;
mod sound;

use std::rc::Rc;

use decoder::{About, Decoder, RATE, Song, Songs};
use file::File;
use machine::{Machine, Mark};
use sound::Filter;

/// Frames computed at a time.
const BLOCK: u64 = 1024;
/// And on the way to another place.
const STRIDE: u64 = RATE as u64;
/// Between the places where it can go back at once, in frames.
const PERIOD: u64 = 10 * RATE as u64;
/// The sound of a frame needs those just before it.
const MARGIN: u64 = 100;
/// How many places: each one takes a hundred kilobytes.
const MOST_MARKS: usize = 500;

pub struct Tune {
    file: File,
    filter: Rc<Filter>,
    /// From 1.
    song: u32,
    /// None until something is heard: most files are only asked what they are.
    machine: Option<Machine>,
    /// The first one is the start of the song, then one for each `PERIOD`.
    marks: Vec<Mark>,
    time: u64,
}

decoder::play_files!(Tune; "with several songs");

impl Decoder for Tune {
    fn open(data: Vec<u8>) -> Result<(Self, About), String> {
        let file = File::read(&data)?;
        let about = About {
            rate: RATE,
            channels: if file.chips.len() > 1 { 2 } else { 1 },
            title: file.title.clone(),
            ..About::default()
        };
        let tune = Self {
            filter: Rc::new(Filter::new(file.clock())),
            song: file.first,
            file,
            machine: None,
            marks: Vec::new(),
            time: 0,
        };
        Ok((tune, about))
    }

    fn render(&mut self, block: &mut Vec<f32>) {
        self.machine();
        let end = self.next_mark().min(self.time + BLOCK);
        let until = self.cycles(end);
        let frames = self.machine().listen(until);
        match frames {
            [only] => block.extend(only),
            [left, right, others @ ..] => {
                for (n, (left, right)) in left.iter().zip(right).enumerate() {
                    let center: f32 = others.iter().map(|chip| 0.5 * chip[n]).sum();
                    // Nobody hears a voice in a single ear.
                    let mix = |near: f32, far: f32| 0.7 * near + 0.3 * far + center;
                    let frame = [mix(*left, *right), mix(*right, *left)];
                    block.extend(frame.map(|sample| sample.clamp(-1.0, 1.0)));
                }
            }
            [] => {}
        }
        self.time = end;
        self.leave_mark();
    }

    fn seek(&mut self, frame: u64) -> u64 {
        self.machine();
        let nearest = (frame.saturating_sub(MARGIN) / PERIOD).min(self.marks.len() as u64 - 1);
        if frame < self.time || nearest * PERIOD > self.time {
            let mark = &self.marks[nearest as usize];
            let machine = self.machine.as_mut().expect("it was started");
            machine.go_back(mark);
            self.time = nearest * PERIOD;
        }
        self.time = frame.min(self.time + STRIDE).min(self.next_mark());
        let until = self.cycles(self.time);
        let left = (self.time + 1) as f64 * self.filter.step - until as f64;
        self.machine().skip(until, left);
        self.leave_mark();
        self.time
    }
}

impl Songs for Tune {
    fn choose(&mut self, number: u32) -> Result<Song, String> {
        let number = if number == 0 { self.file.first } else { number };
        if number > self.file.songs {
            return Err("the file has no such song".to_owned());
        }
        self.song = number;
        self.machine = None;
        Ok(Song {
            number,
            count: self.file.songs,
            artist: self.file.artist.clone(),
            copyright: self.file.copyright.clone(),
        })
    }
}

impl Tune {
    /// Cycles since the start of the song once this frame is there.
    fn cycles(&self, frame: u64) -> u64 {
        (frame * u64::from(self.file.clock())).div_ceil(u64::from(RATE))
    }

    /// Not beyond it at once: it would be missing.
    fn next_mark(&self) -> u64 {
        (self.time / PERIOD + 1) * PERIOD
    }

    fn machine(&mut self) -> &mut Machine {
        self.machine.get_or_insert_with(|| {
            let machine = Machine::new(&self.file, self.song, &self.filter);
            self.marks = vec![machine.mark()];
            self.time = 0;
            machine
        })
    }

    fn leave_mark(&mut self) {
        let next = self.marks.len();
        if self.time == next as u64 * PERIOD && next < MOST_MARKS {
            let machine = self.machine.as_ref().expect("it was started");
            self.marks.push(machine.mark());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Composed for these tests: a note each second. The first two songs follow the picture, the third one the
    /// timer.
    pub const STEPS: &[u8] = include_bytes!("../../fixtures/steps.sid");
    /// Where it starts when it asks for interrupts by itself.
    const BY_ITSELF: u16 = 0x1003 + 3;
    /// What its first song plays, for the chip.
    const NOTES: [u32; 4] = [0x1168, 0x1389, 0x15ed, 0x173b];

    /// With other bytes at some places.
    pub fn changed(changes: &[(usize, &[u8])]) -> Vec<u8> {
        let mut file = STEPS.to_vec();
        for (at, bytes) in changes {
            file[*at..][..bytes.len()].copy_from_slice(bytes);
        }
        file
    }

    fn open(data: Vec<u8>, song: u32) -> Tune {
        let (mut tune, about) = Tune::open(data).unwrap();
        assert_eq!((about.title.as_str(), about.frames), ("Llama steps", None));
        tune.choose(song).unwrap();
        tune
    }

    fn listen(tune: &mut Tune, seconds: u64) -> Vec<f32> {
        let channels = tune.file.chips.len().min(2);
        let wanted = tune.time + seconds * u64::from(RATE);
        let mut samples = Vec::new();
        while tune.time < wanted {
            let (time, length) = (tune.time, samples.len());
            tune.render(&mut samples);
            let frames = (samples.len() - length) / channels;
            assert_eq!(frames as u64, tune.time - time);
        }
        samples.truncate(samples.len() - (tune.time - wanted) as usize * channels);
        samples
    }

    /// Of a simple wave, from how often it rises.
    fn hertz(samples: &[f32]) -> f64 {
        let middle = samples.iter().sum::<f32>() / samples.len() as f32;
        let mut rises = samples.windows(2).enumerate();
        let mut rises = rises
            .by_ref()
            .filter(|(_, pair)| pair[0] < middle && pair[1] >= middle)
            .map(|(at, _)| at);
        let first = rises.next().unwrap();
        let (count, last) = rises.enumerate().last().unwrap();
        (count + 1) as f64 * f64::from(RATE) / (last - first) as f64
    }

    /// The notes heard, one for each `length` frames, against those of the first song from `first`.
    fn check(samples: &[f32], length: usize, first: usize, clock: f64) {
        for (n, note) in samples.chunks_exact(length).enumerate() {
            let wanted = f64::from(NOTES[(first + n) % 4]) * clock / f64::from(1 << 24);
            let found = hertz(&note[length / 4..length * 3 / 4]);
            assert!(
                (found / wanted - 1.0).abs() < 0.01,
                "note {n}: {found} Hz, not {wanted}"
            );
        }
    }

    /// Cycles between the pictures, 50 of which make a note.
    const NOTE: usize = (50 * 312 * 63 * 48_000_u64 / 985_248) as usize;

    #[test]
    fn plays_the_songs() {
        for song in [1, 2] {
            let mut tune = open(STEPS.to_vec(), song);
            let samples = listen(&mut tune, 5);
            // It starts with the first picture.
            check(&samples[960..], NOTE, song as usize - 1, 985_248.0);
            let loudest = samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
            assert!((0.05..1.0).contains(&loudest), "{loudest}");
        }
        // The timer goes a little faster: 60 times in a second.
        let samples = listen(&mut open(STEPS.to_vec(), 3), 5);
        check(&samples[800..], 50 * 0x4026 * 125 / 2566, 2, 985_248.0);
    }

    #[test]
    fn plays_on_other_computers() {
        // NTSC, with the other chip.
        let mut tune = open(changed(&[(0x76, &[0, 0b10_10_00])]), 1);
        let samples = listen(&mut tune, 5);
        check(&samples[800..], 50 * 263 * 65 * 125 / 2664, 0, 1_022_727.0);
        // One chip for each side.
        let mut tune = open(changed(&[(4, &[0, 3]), (0x7a, &[0x42])]), 1);
        let samples = listen(&mut tune, 1);
        let side = |n: usize| {
            samples
                .iter()
                .skip(n)
                .step_by(2)
                .map(|s| s.abs())
                .sum::<f32>()
        };
        assert!(side(0) > 2.0 * side(1) && side(1) > 0.0);
    }

    #[test]
    fn answers_the_interrupts_that_a_song_asks_for() {
        let init = BY_ITSELF.to_be_bytes();
        for kind in [b"RSID", b"PSID"] {
            let file = changed(&[(0, kind), (0xa, &init), (0xc, &[0, 0])]);
            let samples = listen(&mut open(file, 1), 5);
            check(&samples[800..], 50 * 0x4026 * 125 / 2566, 0, 985_248.0);
        }
    }

    #[test]
    fn says_what_a_song_is() {
        let mut tune = Tune::open(STEPS.to_vec()).unwrap().0;
        let song = tune.choose(0).unwrap();
        assert_eq!((song.number, song.count), (2, 3));
        assert_eq!(song.artist, "Llamelody");
        assert_eq!(song.copyright, "2026 Power Llama");
        assert!(tune.choose(4).is_err());
    }

    #[test]
    fn has_the_same_sound_after_seeking() {
        let all = listen(&mut open(STEPS.to_vec(), 1), 32);
        let mut tune = open(STEPS.to_vec(), 1);
        for tenths in [255, 31, 200, 0, 299, 117] {
            let frame = 4800 * tenths;
            while tune.seek(frame) < frame {}
            assert_eq!(tune.time, frame);
            let rest = listen(&mut tune, 2);
            // The filter of the chip is simpler on the way: its state is only close.
            for (n, sample) in rest.iter().enumerate() {
                let expected = all[frame as usize + n];
                assert!(
                    (sample - expected).abs() < 0.03,
                    "{tenths}, {n}: {sample}, {expected}"
                );
            }
        }
    }

    #[test]
    fn stays_in_time_with_programs_that_make_no_sense() {
        // Every instruction somewhere, the one that stops the processor too.
        for seed in 0..40_u32 {
            let mut file = STEPS.to_vec();
            let mut random = seed.wrapping_mul(2_654_435_761) | 1;
            for byte in &mut file[0x7c + 9..] {
                random ^= random << 13;
                random ^= random >> 17;
                random ^= random << 5;
                *byte = random as u8;
            }
            let samples = listen(&mut open(file, 1), 1);
            assert!(samples.iter().all(|sample| sample.is_finite()));
        }
    }
}
