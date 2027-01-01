# My effect, in Rust

An empty plugin for [Power Llama](https://github.com/power-llama/power-llama): an effect that changes the volume. The
functions are explained in the [documentation of plugins](https://github.com/power-llama/plugins/blob/main/docs/api.md).

It needs [Rust](https://rustup.rs/), with its target for WebAssembly:

```bash
rustup target add wasm32-unknown-unknown
```

## Build

```bash
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/my_effect.wasm plugin/effects.wasm
```

Then pack the content of `plugin/`, here with `zip`. Any other tool will do, with `plugin.json` at the root of the zip file:

```bash
(cd plugin && zip -r ../my-effect.llama .)
```

Open `my-effect.llama` with Power Llama to install it, then turn the effect on in the page `Effects` of the preferences.

Tried with Rust 1.100.
