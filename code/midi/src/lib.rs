//! MIDI files: notes, played with the instruments of a sound bank.

use std::sync::Arc;

use decoder::{About, Decoder, RATE};
use rustysynth::{MidiFile, MidiFileSequencer, SoundFont, Synthesizer, SynthesizerSettings};

/// Frames computed at a time.
const BLOCK: usize = 1024;
/// The last notes fade out during this time after the end, in frames.
const TAIL: u64 = 2 * RATE as u64;

/// Frames that the synthesizer computes at a time: the notes only change between them.
const STEP: usize = 64;
/// How many times faster it goes to a far place, and the time then left for the notes to be right.
const FAST: u64 = 64;
const SETTLE: u64 = 4 * RATE as u64;

pub struct Song {
    midi: Arc<MidiFile>,
    bank: Option<Arc<SoundFont>>,
    sequencer: Option<MidiFileSequencer>,
    /// Frames computed since the start.
    time: u64,
    length: u64,
    left: Vec<f32>,
    right: Vec<f32>,
}

decoder::play_files!(Song, "with a sound bank");

impl Decoder for Song {
    fn open(data: Vec<u8>) -> Result<(Self, About), String> {
        // Some are in another file.
        let header = data.windows(4).position(|bytes| bytes == b"MThd");
        let mut notes = &data[header.unwrap_or(0)..];
        let midi = MidiFile::new(&mut notes).map_err(|error| error.to_string())?;
        if midi.get_length() <= 0.0 {
            return Err("the file has no music".to_owned());
        }
        let length = (midi.get_length() * f64::from(RATE)) as u64 + TAIL;
        let about = About {
            rate: RATE,
            channels: 2,
            frames: Some(length),
            needs_bank: true,
            ..About::default()
        };
        let song = Self {
            midi: Arc::new(midi),
            bank: None,
            sequencer: None,
            time: 0,
            length,
            left: Vec::new(),
            right: Vec::new(),
        };
        Ok((song, about))
    }

    fn bank(&mut self, data: Vec<u8>) -> Result<(), String> {
        let bank = SoundFont::new(&mut data.as_slice()).map_err(|error| error.to_string())?;
        self.bank = Some(Arc::new(bank));
        self.begin()
    }

    fn render(&mut self, block: &mut Vec<f32>) {
        if self.time >= self.length {
            return;
        }
        self.compute(BLOCK);
        for (left, right) in self.left.iter().zip(&self.right) {
            let rest = self.length.saturating_sub(self.time);
            let gain = (rest as f32 / TAIL as f32).min(1.0);
            block.extend([left * gain, right * gain]);
            self.time += 1;
        }
    }

    fn seek(&mut self, frame: u64) -> u64 {
        if frame < self.time {
            self.begin().expect("it worked before");
        }
        let end = self.time + FAST * FAST * STEP as u64;
        while self.time < frame.min(end) {
            self.skip(frame - self.time);
        }
        self.time
    }
}

impl Song {
    /// Goes to the start.
    fn begin(&mut self) -> Result<(), String> {
        let bank = self.bank.as_ref().ok_or("no sound bank")?;
        // It only fails with wrong settings or an unusable bank.
        let settings = SynthesizerSettings::new(RATE as i32);
        let synthesizer = Synthesizer::new(bank, &settings).map_err(|error| error.to_string())?;
        let mut sequencer = MidiFileSequencer::new(synthesizer);
        sequencer.play(&self.midi, false);
        self.sequencer = Some(sequencer);
        self.time = 0;
        Ok(())
    }

    fn compute(&mut self, count: usize) {
        self.left.resize(count, 0.0);
        self.right.resize(count, 0.0);
        let sequencer = self.sequencer.as_mut().expect("the bank comes first");
        sequencer.render(&mut self.left, &mut self.right);
    }

    /// Goes further without listening, by `frames` at most.
    fn skip(&mut self, frames: u64) {
        let within = self.time % STEP as u64;
        let jump = FAST * STEP as u64;
        let sequencer = self.sequencer.as_mut().expect("the bank comes first");
        self.time += if frames < jump + SETTLE {
            let count = frames.min(BLOCK as u64);
            self.compute(count as usize);
            count
        } else if within > 0 {
            let count = STEP as u64 - within;
            self.compute(count as usize);
            count
        } else {
            sequencer.set_speed(FAST as f64);
            self.compute(STEP);
            let sequencer = self.sequencer.as_mut().expect("the bank comes first");
            sequencer.set_speed(1.0);
            jump
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A note each second for 20 s, over another one from 2 to 18 s.
    const STEPS: &[u8] = include_bytes!("../../fixtures/steps.mid");
    /// A single instrument, with a sine wave.
    const BANK: &[u8] = include_bytes!("../../fixtures/steps.sf2");

    fn open() -> Song {
        let (mut song, about) = Song::open(STEPS.to_vec()).unwrap();
        assert!(about.needs_bank);
        song.bank(BANK.to_vec()).unwrap();
        song
    }

    fn listen(song: &mut Song) -> Vec<f32> {
        let left = song.length.saturating_sub(song.time) as usize;
        let mut samples = Vec::new();
        loop {
            let before = samples.len();
            song.render(&mut samples);
            if samples.len() == before {
                break;
            }
        }
        samples.truncate(2 * left);
        samples
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |max, s| max.max(s.abs()))
    }

    #[test]
    fn plays_until_the_last_note_fades() {
        let mut song = open();
        let seconds = song.length as f64 / f64::from(RATE);
        assert!((21.5..22.0).contains(&seconds), "{seconds}");
        let samples = listen(&mut song);
        assert_eq!((samples.len() / 2) as u64, song.length);
        for second in samples[..20 * 96_000].chunks(96_000) {
            assert!((0.02..1.0).contains(&peak(second)), "{}", peak(second));
        }
        assert!(peak(&samples[samples.len() - 200..]) < 0.001);
    }

    #[test]
    fn has_the_same_notes_after_seeking() {
        let all = listen(&mut open());
        let mut song = open();
        for seconds in [15, 19, 1, 0, 60] {
            let frame = 48_000 * seconds;
            while song.seek(frame) < frame {}
            assert_eq!(song.time, frame);
            let rest = listen(&mut song);
            let expected = &all[(2 * frame as usize).min(all.len())..];
            assert_eq!(rest.len(), expected.len(), "at {seconds} s");
            // The held note is not at the same place of its wave: only the loudness is the same.
            for (rest, expected) in rest.chunks(48_000).zip(expected.chunks(48_000)) {
                let level = |s: &[f32]| (s.iter().map(|s| s * s).sum::<f32>() / 48_000.0).sqrt();
                let (level, expected) = (level(rest), level(expected));
                let near = (level - expected).abs() < 0.002 + 0.1 * expected;
                assert!(near, "after {seconds} s: {level}, not {expected}");
            }
        }
    }

    #[test]
    fn reads_files_in_another_one() {
        let mut data = b"RIFF\0\0\0\0RMIDdata\0\0\0\0".to_vec();
        data.extend_from_slice(STEPS);
        assert_eq!(Song::open(data).unwrap().0.length, open().length);
    }

    #[test]
    fn refuses_damaged_files() {
        for length in [0, 4, 14, 100] {
            assert!(
                Song::open(STEPS[..length].to_vec()).is_err(),
                "{length} bytes"
            );
        }
        assert!(open().bank(STEPS.to_vec()).is_err());
    }
}
