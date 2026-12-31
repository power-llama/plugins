//! A reverb and a compressor.

mod compressor;
mod reverb;

use compressor::Compressor;
use effect::Effect;
use reverb::Reverb;

/// In the order of `effects.json`.
pub fn start(effect: usize, rate: u32, channels: usize) -> Option<Box<dyn Effect>> {
    match effect {
        0 => Some(Box::new(Reverb::new(rate, channels))),
        1 => Some(Box::new(Compressor::new(rate, channels))),
        _ => None,
    }
}

effect::apply_with!(start);
