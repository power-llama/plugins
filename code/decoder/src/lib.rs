//! What a plugin of formats gives to the program: the functions that it calls, and the texts and sounds that
//! they answer. See `docs/api.md` for what each one does.

use std::cell::RefCell;

/// Of the sound, in hertz: what most computers play.
pub const RATE: u32 = 48_000;

/// What a file is.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct About {
    pub rate: u32,
    pub channels: u32,
    /// Until the end, if it is known.
    pub frames: Option<u64>,
    pub title: String,
    /// Names given by the author.
    pub samples: Vec<String>,
    pub instruments: Vec<String>,
    /// It only plays with a sound bank.
    pub needs_bank: bool,
}

/// Plays whole files.
pub trait Decoder: Sized {
    fn open(data: Vec<u8>) -> Result<(Self, About), String>;

    /// Gives the sound bank, before the first `render`.
    fn bank(&mut self, _data: Vec<u8>) -> Result<(), String> {
        Ok(())
    }

    /// Adds the next frames, about a thousand. None: the end.
    fn render(&mut self, block: &mut Vec<f32>);

    /// Gets closer to a frame, in a few milliseconds. Returns where it is: the program asks again until it is
    /// there.
    fn seek(&mut self, frame: u64) -> u64;
}

/// One of the songs of a file, that never ends by itself: the user, or a list of durations, says when.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Song {
    /// From 1.
    pub number: u32,
    /// How many the file has.
    pub count: u32,
    pub artist: String,
    pub copyright: String,
}

pub trait Songs: Decoder {
    /// Goes to the start of a song. 0: the one that the file names.
    fn choose(&mut self, number: u32) -> Result<Song, String>;
}

/// The sound of Ogg files, of which the program reads the packets.
#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    pub rate: u32,
    pub channels: u32,
    /// Packets between the first one and the sound.
    pub headers: u32,
    /// Frames in each packet.
    pub packet: u32,
}

pub trait Packets: Sized {
    /// From the first packet.
    fn open(header: &[u8]) -> Result<(Self, Stream), String>;

    /// Adds the sound of a packet: nothing when it is damaged.
    fn decode(&mut self, packet: &[u8], block: &mut Vec<f32>);
}

/// A place for the program to write `size` bytes.
pub fn alloc(size: usize) -> *mut u8 {
    let bytes: Box<[u8]> = vec![0; size].into();
    Box::into_raw(bytes).cast()
}

/// Takes what the program wrote.
///
/// # Safety
/// `place` comes from `alloc` with the same size, and is not used any more.
pub unsafe fn take(place: *mut u8, size: usize) -> Vec<u8> {
    let bytes = std::ptr::slice_from_raw_parts_mut(place, size);
    unsafe { Box::from_raw(bytes) }.into_vec()
}

thread_local! {
    static ANSWER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Keeps the bytes until the next answer: their place, then their size.
fn answer(fill: impl FnOnce(&mut Vec<u8>)) -> u64 {
    ANSWER.with_borrow_mut(|bytes| {
        bytes.clear();
        fill(bytes);
        (bytes.as_ptr() as u64) << 32 | bytes.len() as u64
    })
}

pub fn answer_text(text: &str) -> u64 {
    answer(|bytes| bytes.extend_from_slice(text.as_bytes()))
}

pub fn answer_sound(samples: &[f32]) -> u64 {
    answer(|bytes| bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes())))
}

fn quoted(text: &str) -> String {
    let mut quoted = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => quoted.extend(['\\', c]),
            c if c < ' ' => quoted += &format!("\\u{:04x}", c as u32),
            c => quoted.push(c),
        }
    }
    quoted + "\""
}

pub fn error(text: &str) -> String {
    format!("{{\"error\":{}}}", quoted(text))
}

impl About {
    pub fn json(&self) -> String {
        let list = |names: &[String]| {
            let names: Vec<_> = names.iter().map(|name| quoted(name)).collect();
            names.join(",")
        };
        let frames = self.frames.map_or("null".to_owned(), |n| n.to_string());
        format!(
            "{{\"rate\":{},\"channels\":{},\"frames\":{frames},\"title\":{},\"samples\":[{}],\
             \"instruments\":[{}],\"needs_bank\":{}}}",
            self.rate,
            self.channels,
            quoted(&self.title),
            list(&self.samples),
            list(&self.instruments),
            self.needs_bank,
        )
    }
}

impl Song {
    pub fn json(&self) -> String {
        format!(
            "{{\"number\":{},\"count\":{},\"artist\":{},\"copyright\":{}}}",
            self.number,
            self.count,
            quoted(&self.artist),
            quoted(&self.copyright),
        )
    }
}

impl Stream {
    pub fn json(&self) -> String {
        format!(
            "{{\"rate\":{},\"channels\":{},\"headers\":{},\"packet\":{}}}",
            self.rate, self.channels, self.headers, self.packet,
        )
    }
}

/// The functions of a plugin that plays files with this `Decoder`. A text after it: it takes a sound bank. After a
/// semicolon: it is also `Songs`.
#[macro_export]
macro_rules! play_files {
    ($decoder:ty $(, $bank:literal)? $(; $songs:literal)?) => {
        #[cfg(target_arch = "wasm32")]
        mod exports {
            use super::*;
            use std::cell::RefCell;

            thread_local! {
                static PLAYED: RefCell<Option<$decoder>> = const { RefCell::new(None) };
                static BLOCK: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
            }

            fn with<T>(run: impl FnOnce(&mut $decoder) -> T) -> T {
                PLAYED.with_borrow_mut(|played| run(played.as_mut().expect("a file is open")))
            }

            #[unsafe(no_mangle)]
            extern "C" fn power_alloc(size: usize) -> *mut u8 {
                $crate::alloc(size)
            }

            #[unsafe(no_mangle)]
            unsafe extern "C" fn power_open(place: *mut u8, size: usize) -> u64 {
                let data = unsafe { $crate::take(place, size) };
                let text = match <$decoder as $crate::Decoder>::open(data) {
                    Ok((decoder, about)) => {
                        PLAYED.set(Some(decoder));
                        about.json()
                    }
                    Err(error) => $crate::error(&error),
                };
                $crate::answer_text(&text)
            }

            $(
            #[doc = $bank]
            #[unsafe(no_mangle)]
            unsafe extern "C" fn power_bank(place: *mut u8, size: usize) -> u64 {
                let data = unsafe { $crate::take(place, size) };
                let result = with(|decoder| $crate::Decoder::bank(decoder, data));
                let text = result.map_or_else(|error| $crate::error(&error), |()| "{}".to_owned());
                $crate::answer_text(&text)
            }
            )?

            $(
            #[doc = $songs]
            #[unsafe(no_mangle)]
            extern "C" fn power_song(number: u32) -> u64 {
                let song = with(|decoder| $crate::Songs::choose(decoder, number));
                let text = song.map_or_else(|error| $crate::error(&error), |song| song.json());
                $crate::answer_text(&text)
            }
            )?

            #[unsafe(no_mangle)]
            extern "C" fn power_render() -> u64 {
                BLOCK.with_borrow_mut(|block| {
                    block.clear();
                    with(|decoder| $crate::Decoder::render(decoder, block));
                    $crate::answer_sound(block)
                })
            }

            #[unsafe(no_mangle)]
            extern "C" fn power_seek(frame: u64) -> u64 {
                with(|decoder| $crate::Decoder::seek(decoder, frame))
            }
        }
    };
}

/// The functions of a plugin that plays the packets of Ogg files with this type of `Packets`.
#[macro_export]
macro_rules! play_packets {
    ($packets:ty) => {
        #[cfg(target_arch = "wasm32")]
        mod exports {
            use super::*;
            use std::cell::RefCell;

            thread_local! {
                static PLAYED: RefCell<Option<$packets>> = const { RefCell::new(None) };
            }

            #[unsafe(no_mangle)]
            extern "C" fn power_alloc(size: usize) -> *mut u8 {
                $crate::alloc(size)
            }

            #[unsafe(no_mangle)]
            unsafe extern "C" fn power_packets(place: *mut u8, size: usize) -> u64 {
                let header = unsafe { $crate::take(place, size) };
                let text = match <$packets as $crate::Packets>::open(&header) {
                    Ok((packets, stream)) => {
                        PLAYED.set(Some(packets));
                        stream.json()
                    }
                    Err(error) => $crate::error(&error),
                };
                $crate::answer_text(&text)
            }

            #[unsafe(no_mangle)]
            unsafe extern "C" fn power_decode(place: *mut u8, size: usize) -> u64 {
                let packet = unsafe { $crate::take(place, size) };
                let mut block = Vec::new();
                PLAYED.with_borrow_mut(|played| {
                    let played = played.as_mut().expect("a stream is open");
                    $crate::Packets::decode(played, &packet, &mut block);
                });
                $crate::answer_sound(&block)
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_texts_that_the_program_reads() {
        assert_eq!(quoted("a \"b\\\" \u{1} é"), "\"a \\\"b\\\\\\\" \\u0001 é\"");
        let about = About {
            rate: 48_000,
            channels: 2,
            samples: vec!["a".to_owned(), String::new()],
            ..About::default()
        };
        let expected = "{\"rate\":48000,\"channels\":2,\"frames\":null,\"title\":\"\",\
                        \"samples\":[\"a\",\"\"],\"instruments\":[],\"needs_bank\":false}";
        assert_eq!(about.json(), expected);
        let song = Song {
            number: 2,
            count: 3,
            artist: "a".to_owned(),
            ..Song::default()
        };
        let expected = "{\"number\":2,\"count\":3,\"artist\":\"a\",\"copyright\":\"\"}";
        assert_eq!(song.json(), expected);
    }

    #[test]
    fn takes_back_what_it_gave() {
        let place = alloc(5);
        // SAFETY: the place has this size.
        let bytes = unsafe {
            place.copy_from(b"llama".as_ptr(), 5);
            take(place, 5)
        };
        assert_eq!(bytes, b"llama");
        assert!(unsafe { take(alloc(0), 0) }.is_empty());
    }
}
