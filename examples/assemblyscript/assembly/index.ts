/** The most frames that the program gives at once. */
const BLOCK = 256;

let channels = 0;
/** 1 changes nothing. */
let level: f32 = 1;
/** Where the program writes the sound, and reads it again. It never moves. */
let samples = new StaticArray<f32>(0);

/** `effect`: its place in `effects.json`, which only has one. */
export function power_start(effect: i32, rate: i32, count: i32): usize {
  channels = count;
  samples = new StaticArray<f32>(BLOCK * count);
  return changetype<usize>(samples);
}

/** `parameter`: its place in the `parameters` of `effects.json`. */
export function power_set(parameter: i32, value: f32): void {
  if (parameter == 0) {
    level = value / 100;
  }
}

export function power_process(frames: i32): void {
  const end = frames * channels;
  for (let i = 0; i < end; i++) {
    samples[i] *= level;
  }
}

/** An effect that remembers the sound, such as an echo, forgets it here. */
export function power_reset(): void {}
