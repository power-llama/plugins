//! What a `.sid` file says: a program for the Commodore 64, and how to play its songs.

/// The first version of the format ends its header there.
const SHORT_HEADER: usize = 0x76;
const HEADER: usize = 0x7c;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Mos6581,
    Mos8580,
}

/// A sound chip, and its place in the memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chip {
    pub model: Model,
    pub address: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct File {
    /// It needs a whole computer, and not only a processor that calls `play`.
    pub is_real: bool,
    pub title: String,
    pub artist: String,
    pub copyright: String,
    pub songs: u32,
    /// The one to start with, from 1.
    pub first: u32,
    /// Where the program goes.
    pub load: u16,
    /// Starts a song.
    pub init: u16,
    /// Called again and again. 0: `init` asks the computer for it.
    pub play: u16,
    /// By song: called by the timer, and not at each picture.
    speed: u32,
    pub is_ntsc: bool,
    pub chips: Vec<Chip>,
    pub program: Vec<u8>,
}

impl File {
    pub fn read(data: &[u8]) -> Result<Self, String> {
        let damaged = || "the file is damaged".to_owned();
        let is_real = data.starts_with(b"RSID");
        if data.len() < SHORT_HEADER || !(is_real || data.starts_with(b"PSID")) {
            return Err(damaged());
        }
        let word = |at: usize| u16::from_be_bytes([data[at], data[at + 1]]);
        let text = |at: usize| {
            let text = data[at..at + 32].iter().take_while(|byte| **byte != 0);
            let text: String = text.map(|byte| char::from(*byte)).collect();
            text.replace(char::is_control, " ").trim().to_owned()
        };
        let version = word(4);
        let start = usize::from(word(6));
        if start < SHORT_HEADER || (version >= 2 && start < HEADER) {
            return Err(damaged());
        }
        let mut program = data.get(start..).ok_or_else(damaged)?;
        let mut load = word(8);
        if load == 0 {
            let (address, rest) = program.split_first_chunk().ok_or_else(damaged)?;
            (load, program) = (u16::from_le_bytes(*address), rest);
        }
        if program.is_empty() {
            return Err(damaged());
        }
        let flags = if version >= 2 { word(0x76) } else { 0 };
        // The first ones have another meaning in each kind of files.
        if is_real && flags & 2 != 0 {
            return Err("it is written in BASIC, which the plugin does not have".to_owned());
        }
        if !is_real && flags & 1 != 0 {
            return Err("it needs another program, which the plugin does not have".to_owned());
        }
        let model = |bits: u16, unknown| match bits & 3 {
            1 => Model::Mos6581,
            2 => Model::Mos8580,
            _ => unknown,
        };
        let first_model = model(flags >> 4, Model::Mos6581);
        let mut chips = vec![Chip {
            model: first_model,
            address: 0xd400,
        }];
        for (number, since) in [(1, 3), (2, 4)] {
            let place = data[0x79 + number];
            let is_place = place & 1 == 0 && matches!(place, 0x42..=0x7e | 0xe0..=0xfe);
            if version >= since && is_place {
                chips.push(Chip {
                    model: model(flags >> (4 + 2 * number), first_model),
                    address: 0xd000 | u16::from(place) << 4,
                });
            }
        }
        let songs = u32::from(word(0xe)).clamp(1, 256);
        let first = u32::from(word(0x10));
        Ok(Self {
            is_real,
            title: text(0x16),
            artist: text(0x36),
            copyright: text(0x56),
            songs,
            first: if (1..=songs).contains(&first) {
                first
            } else {
                1
            },
            load,
            init: if word(0xa) == 0 { load } else { word(0xa) },
            play: if is_real { 0 } else { word(0xc) },
            speed: u32::from(word(0x12)) << 16 | u32::from(word(0x14)),
            is_ntsc: flags >> 2 & 3 == 2,
            chips,
            // What is beyond the memory does not exist.
            program: program[..program.len().min(0x1_0000 - usize::from(load))].to_vec(),
        })
    }

    /// Whether the timer calls `play` for this song, from 1. The last bit is for all those after it.
    pub fn uses_timer(&self, song: u32) -> bool {
        self.speed >> (song - 1).min(31) & 1 != 0
    }

    /// Cycles of the processor in a second.
    pub fn clock(&self) -> u32 {
        if self.is_ntsc { 1_022_727 } else { 985_248 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{STEPS, changed};

    #[test]
    fn reads_what_the_file_says() {
        let file = File::read(STEPS).unwrap();
        assert_eq!(file.title, "Llama steps");
        assert_eq!((file.songs, file.first), (3, 2));
        assert_eq!((file.load, file.init, file.play), (0x1000, 0x1000, 0x1003));
        assert!(!file.uses_timer(1) && file.uses_timer(3) && !file.uses_timer(200));
        let chip = |model, address| Chip { model, address };
        assert_eq!(file.chips, [chip(Model::Mos6581, 0xd400)]);
        assert_eq!(file.clock(), 985_248);

        let more: [(usize, &[u8]); 4] = [
            (4, &[0, 4]),
            (0x36, b"\xe9t\xe9\0"),
            (0x76, &[1, 0b10_10_10_00]),
            (0x7a, &[0x42, 0xe0]),
        ];
        let file = File::read(&changed(&more)).unwrap();
        assert_eq!((file.artist.as_str(), file.clock()), ("été", 1_022_727));
        let chips = [
            chip(Model::Mos8580, 0xd400),
            chip(Model::Mos8580, 0xd420),
            chip(Model::Mos6581, 0xde00),
        ];
        assert_eq!(file.chips, chips);
        // Older versions do not have them.
        let old = changed(&[(0x7a, &[0x42, 0xe0])]);
        assert_eq!(File::read(&old).unwrap().chips.len(), 1);
    }

    #[test]
    fn refuses_what_it_cannot_play() {
        for length in [0, 4, 0x75, 0x7c, 0x7e] {
            assert!(File::read(&STEPS[..length]).is_err(), "{length} bytes");
        }
        assert!(File::read(&vec![0; 1000]).is_err());
        for (kind, flags) in [(b"RSID", 2), (b"PSID", 1)] {
            let file = changed(&[(0, kind), (0x77, &[flags])]);
            assert!(File::read(&file).is_err());
        }
        // Numbers that make no sense.
        let file = changed(&[(8, &[0xff, 0xff]), (0xe, &[0xff; 4])]);
        let file = File::read(&file).unwrap();
        assert_eq!((file.songs, file.first, file.program.len()), (256, 1, 1));
    }
}
