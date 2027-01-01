//! What a plugin of effects gives to the program: the functions that it calls. See `docs/api.md` for what each
//! one does.

/// The most frames that are given at once.
pub const BLOCK: usize = 256;

/// Something that changes the sound, for a rate and a number of channels.
pub trait Effect {
    /// `number`: the place of the parameter in `effects.json`. All of them come before the first sound.
    fn set(&mut self, number: usize, value: f32);

    /// Changes whole frames: a sample for each channel, then those of the next frame.
    fn process(&mut self, samples: &mut [f32]);

    /// Forgets the sound: what comes next is from elsewhere.
    fn reset(&mut self);
}

/// Numbers that are too small to be heard are very slow for processors.
pub fn audible(sample: f32) -> f32 {
    if sample.abs() < 1e-15 { 0.0 } else { sample }
}

pub struct Running {
    effect: Box<dyn Effect>,
    samples: Vec<f32>,
    channels: usize,
}

impl Running {
    pub fn new(effect: Box<dyn Effect>, channels: usize) -> Self {
        Self {
            effect,
            samples: vec![0.0; BLOCK * channels],
            channels,
        }
    }

    pub fn place(&mut self) -> *mut f32 {
        self.samples.as_mut_ptr()
    }

    pub fn effect(&mut self) -> &mut dyn Effect {
        &mut *self.effect
    }

    pub fn process(&mut self, frames: usize) {
        self.effect
            .process(&mut self.samples[..frames * self.channels]);
    }
}

/// Writes the functions of a plugin. `$start` takes the place of an effect in `effects.json`, a rate and a number
/// of channels, and gives an `Option<Box<dyn Effect>>`: none if it has nothing to do with this sound.
#[macro_export]
macro_rules! apply_with {
    ($start:ident) => {
        #[cfg(target_arch = "wasm32")]
        mod exports {
            use std::cell::RefCell;

            thread_local! {
                static RUNNING: RefCell<Option<$crate::Running>> = const { RefCell::new(None) };
            }

            fn with(change: impl FnOnce(&mut $crate::Running)) {
                RUNNING
                    .with_borrow_mut(|running| change(running.as_mut().expect("it was started")));
            }

            #[unsafe(no_mangle)]
            extern "C" fn power_start(effect: usize, rate: u32, channels: usize) -> *mut f32 {
                let effect = super::$start(effect, rate, channels);
                RUNNING.with_borrow_mut(|running| {
                    *running = effect.map(|effect| $crate::Running::new(effect, channels));
                    let running = running.as_mut();
                    running.map_or(std::ptr::null_mut(), $crate::Running::place)
                })
            }

            #[unsafe(no_mangle)]
            extern "C" fn power_set(number: usize, value: f32) {
                with(|running| running.effect().set(number, value));
            }

            #[unsafe(no_mangle)]
            extern "C" fn power_process(frames: usize) {
                with(|running| running.process(frames));
            }

            #[unsafe(no_mangle)]
            extern "C" fn power_reset() {
                with(|running| running.effect().reset());
            }
        }
    };
}
