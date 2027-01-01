use std::cell::RefCell;

/// The most frames that the program gives at once.
const BLOCK: usize = 256;

struct Effect {
    channels: usize,
    /// 1 changes nothing.
    level: f32,
    /// Where the program writes the sound, and reads it again. It never moves.
    samples: Vec<f32>,
}

thread_local! {
    static EFFECT: RefCell<Effect> = const {
        RefCell::new(Effect { channels: 0, level: 1.0, samples: Vec::new() })
    };
}

/// `_effect`: its place in `effects.json`, which only has one.
#[unsafe(no_mangle)]
extern "C" fn power_start(_effect: u32, _rate: u32, channels: usize) -> *mut f32 {
    EFFECT.with_borrow_mut(|effect| {
        effect.channels = channels;
        effect.samples = vec![0.0; BLOCK * channels];
        effect.samples.as_mut_ptr()
    })
}

/// `parameter`: its place in the `parameters` of `effects.json`.
#[unsafe(no_mangle)]
extern "C" fn power_set(parameter: u32, value: f32) {
    EFFECT.with_borrow_mut(|effect| {
        if parameter == 0 {
            effect.level = value / 100.0;
        }
    });
}

#[unsafe(no_mangle)]
extern "C" fn power_process(frames: usize) {
    EFFECT.with_borrow_mut(|effect| {
        for sample in &mut effect.samples[..frames * effect.channels] {
            *sample *= effect.level;
        }
    });
}

/// An effect that remembers the sound, such as an echo, forgets it here.
#[unsafe(no_mangle)]
extern "C" fn power_reset() {}
