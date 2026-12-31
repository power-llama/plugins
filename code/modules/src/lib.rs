//! MOD, S3M, XM and IT modules: sounds, and the notes that play them.

use decoder::{About, Decoder, RATE};
use mpt::module::SampleData;
use mpt::{Module, Player, RenderConfig};

/// Frames computed at a time.
const BLOCK: usize = 1024;
/// And on the way to another place.
const STRIDE: u64 = 16 * BLOCK as u64;
/// Longer modules play until they stop, with an unknown duration: finding their end would take too long.
const LONGEST: u64 = 1800 * RATE as u64;

pub struct Tune {
    module: Module,
    player: Player,
    time: u64,
}

decoder::play_files!(Tune);

impl Decoder for Tune {
    fn open(data: Vec<u8>) -> Result<(Self, About), String> {
        let module = mpt::parse_module(&data).map_err(|error| error.to_string())?;
        let about = About {
            rate: RATE,
            channels: 2,
            frames: frames(&module),
            title: line(&module.title),
            samples: names(module.samples.iter().map(|sample| &sample.name)),
            instruments: names(module.instruments.iter().map(|instrument| &instrument.name)),
            needs_bank: false,
        };
        let player = player(module.clone());
        let tune = Self {
            module,
            player,
            time: 0,
        };
        Ok((tune, about))
    }

    fn render(&mut self, block: &mut Vec<f32>) {
        if self.player.is_finished() {
            return;
        }
        block.resize(2 * BLOCK, 0.0);
        self.player.render(block);
        self.time += BLOCK as u64;
    }

    fn seek(&mut self, frame: u64) -> u64 {
        if frame < self.time {
            self.player = player(self.module.clone());
            self.time = 0;
        }
        let end = frame.min(self.time + STRIDE);
        let mut block = [0.0; 2 * BLOCK];
        while self.time < end {
            // Silence comes next.
            if self.player.is_finished() {
                self.time = frame;
                break;
            }
            let count = (end - self.time).min(BLOCK as u64);
            self.player.render(&mut block[..2 * count as usize]);
            self.time += count;
        }
        self.time
    }
}

fn line(text: &str) -> String {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    text.trim().to_owned()
}

/// Authors write messages there: empty lines between others stay.
fn names<'a>(all: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut names: Vec<String> = all.map(|name| line(name)).collect();
    let used = names.iter().rposition(|name| !name.is_empty());
    names.truncate(used.map_or(0, |last| last + 1));
    names
}

fn player(module: Module) -> Player {
    let mut config = RenderConfig::default();
    config.sample_rate = f64::from(RATE);
    Player::new(module, config)
}

/// Frames until the end. The notes tell it: they are played without their sounds, which is fast.
fn frames(module: &Module) -> Option<u64> {
    let mut silent = module.clone();
    for sample in &mut silent.samples {
        sample.data = SampleData::Mono8(Vec::new());
        sample.adlib = None;
    }
    let mut player = player(silent);
    let mut frame = [0.0; 2];
    for frames in 0..LONGEST {
        player.render(&mut frame);
        if player.is_finished() {
            return Some(frames);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same tune in each format, composed for these tests.
    const TUNES: [&[u8]; 4] = [
        include_bytes!("../../fixtures/steps.mod"),
        include_bytes!("../../fixtures/steps.s3m"),
        include_bytes!("../../fixtures/steps.xm"),
        include_bytes!("../../fixtures/steps.it"),
    ];

    fn open(data: &[u8]) -> (Tune, About) {
        Tune::open(data.to_vec()).unwrap()
    }

    /// Until the end that was told.
    fn listen(tune: &mut Tune, about: &About) -> Vec<f32> {
        let left = about.frames.unwrap().saturating_sub(tune.time) as usize;
        let mut samples = Vec::new();
        while samples.len() < 2 * left {
            let mut block = Vec::new();
            tune.render(&mut block);
            assert!(!block.is_empty());
            samples.append(&mut block);
        }
        samples.truncate(2 * left);
        samples
    }

    #[test]
    fn tells_the_title_and_the_names() {
        for data in TUNES {
            let (_, about) = open(data);
            assert_eq!(about.title, "Llama steps");
            assert_eq!(about.samples, ["soft wave", "noise hit"]);
            // 136 rows of 6 ticks, at 50 ticks a second, then the end fades out.
            assert_eq!(about.frames.unwrap() / 48, 16_420);
        }
    }

    #[test]
    fn keeps_empty_lines_in_messages() {
        let all = ["", " by a\u{1}\0 llama ", "", "hello", "", " "].map(str::to_owned);
        assert_eq!(names(all.iter()), ["", "by a llama", "", "hello"]);
    }

    #[test]
    fn plays_until_the_end() {
        for data in TUNES {
            let (mut tune, about) = open(data);
            let peak = listen(&mut tune, &about);
            let peak = peak.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
            assert!((0.05..1.0).contains(&peak), "{peak}");
            let mut block = Vec::new();
            while tune.time < about.frames.unwrap() + 10 * u64::from(RATE) {
                block.clear();
                tune.render(&mut block);
                if block.is_empty() {
                    break;
                }
            }
            assert!(block.is_empty());
        }
    }

    #[test]
    fn seeks_to_the_exact_frame() {
        for data in TUNES {
            let (mut tune, about) = open(data);
            let all = listen(&mut tune, &about);
            // Forward, back, to the start and to the end.
            for seconds in [9, 12, 3, 0, 60] {
                let frame = 48_000 * seconds;
                while tune.seek(frame) < frame {}
                assert_eq!(tune.time, frame);
                let rest = listen(&mut tune, &about);
                let expected = &all[(2 * frame as usize).min(all.len())..];
                assert_eq!(rest.len(), expected.len(), "at {seconds} s");
                let far = |(a, b): (&f32, &f32)| (a - b).abs() > 0.001;
                assert!(!rest.iter().zip(expected).any(far), "at {seconds} s");
            }
        }
    }

    #[test]
    fn refuses_damaged_files() {
        for data in TUNES {
            for length in [0, 20, 60] {
                let tune = Tune::open(data[..length].to_vec());
                assert!(tune.is_err(), "{length} bytes");
            }
        }
    }
}
