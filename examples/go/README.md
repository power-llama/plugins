# My effect, in Go

An empty plugin for [Power Llama](https://github.com/power-llama/power-llama): an effect that changes the volume. The
functions are explained in the [documentation of plugins](https://github.com/power-llama/plugins/blob/main/docs/api.md).

It needs [Go](https://go.dev/dl/) and [TinyGo](https://tinygo.org/getting-started/install/). The compiler of Go itself does
not suit: its WebAssembly asks for functions that the program does not give to plugins.

## Build

```bash
tinygo build -target=wasm-unknown -gc=conservative -no-debug -o plugin/effects.wasm .
```

- `-gc=conservative` frees the memory: without it, this target never does.
- The functions are exported with `//export`. Those with `//go:wasmexport` stop the plugin when `_initialize` was not
  called from outside, which the program does not do.

Then pack the content of `plugin/`, here with `zip`. Any other tool will do, with `plugin.json` at the root of the zip file:

```bash
(cd plugin && zip -r ../my-effect.llama .)
```

Open `my-effect.llama` with Power Llama to install it, then turn the effect on in the page `Effects` of the preferences.

Tried with TinyGo 0.45 and Go 1.26.
