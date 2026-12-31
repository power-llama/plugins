# Plugins of Power Llama

What most people do not need in [Power Llama](https://github.com/power-llama/power-llama), an audio player, and
that others add on demand: visualizations, formats, sources, effects and pictures.

| Plugin | |
| --- | --- |
| [`midi`](plugins/midi) | MIDI files, with a sound bank |
| [`modules`](plugins/modules) | the music of trackers: MOD, S3M, XM and IT |
| [`speex`](plugins/speex) | Speex, a format for voices, in files and streams |
| [`visualizations`](plugins/visualizations) | eight effects that follow the music |

Only ours are planned for now: the interface may still change. It will be documented for
everyone once it is stable.

## Files

| | |
| --- | --- |
| `plugins/ID/` | a plugin: `plugin.json`, and its files. Its own `LICENSE` if it is not that of the repository |
| `code/` | the Rust code of the plugins of formats, with its tests: `check` runs what is in `plugins/` |
| `packages/ID-VERSION.llama` | what players download: a zip file with a name of its own, that Power Llama installs when it opens it. Written by `build.py` |
| `catalog.json` | the list that players read, with the size and the SHA-256 of each package. Written by `build.py` |

Players read `catalog.json` and `packages/` on the branch `main`: a merge publishes. These names and the fields below
are promises to the versions already installed.

## `plugin.json`

```json
{
  "id": "modules",
  "kind": "formats",
  "name": "Tracker modules",
  "description": "Plays the music of trackers.",
  "version": "1.0.0",
  "interface": 2,
  "license": "MIT",
  "formats": [
    {
      "name": "Impulse Tracker",
      "extensions": ["it"],
      "types": ["audio/x-it"],
      "signatures": [{ "at": 0, "bytes": "494d504d" }]
    }
  ]
}
```

| Field | |
| --- | --- |
| `id` | the name of the folder: lower case letters, digits and dashes. It never changes |
| `kind` | `visualizations`, `formats`, `sources`, `effects` or `pictures` |
| `version` | `X.Y.Z`. Each change needs a new one, or it would not reach those who have the plugin |
| `interface` | the first version of the interface that suits the plugin (`INTERFACE`, in `src/plugins/package.rs` of the program). Older programs do not install it |
| `formats` | for this kind only: what it plays. `signatures` are bytes, in hexadecimal, at a place of the first 2048 bytes of a file; one is enough. They win over the extension. `types` are the MIME types that desktops give to these files |
| `offers` | for the other kinds: the names of what it brings |
| `translations` | by code of a language, such as `fr` or `zh-Hans`: its `name`, `description` and `offers`. The others see English |

## Formats

`decoder.wasm` is WebAssembly, for all systems. The program compiles it when it installs the plugin. It imports nothing, and
only reaches its own memory: the program gives it the files. It has a time for each answer, and is stopped after that: ten
seconds to open a file, two for the rest.

It exports its `memory`, and these functions. An *answer* is a 64-bit number: a place in the memory in the high half, and a
size in bytes in the low half, which stay right until the next call.

| | |
| --- | --- |
| `power_alloc(size) -> place` | a place where the program writes what it gives. The plugin then owns it |
| `power_open(place, size) -> answer` | takes a whole file, and says what it is, in JSON |
| `power_bank(place, size) -> answer` | only if it plays with a sound bank: takes one before the sound, and answers `{}` |
| `power_render() -> answer` | the next samples: 32-bit floats, channel after channel, for about a thousand frames. None is the end |
| `power_seek(frame: i64) -> i64` | gets closer to a frame, in a few milliseconds, and says where it is. The program calls it until it is there |

`power_open` answers `{"rate": 48000, "channels": 2}`, with what it knows of `frames` (the whole length), `title`, `samples` and
`instruments` (lists of names), and `needs_bank`. Any answer in JSON can be `{"error": "why"}` instead.

The program reads Ogg files itself, also from the Internet. For their sound, a plugin exports instead:

| | |
| --- | --- |
| `power_packets(place, size) -> answer` | takes the first packet, and starts again from there. Answers `rate`, `channels`, `headers` (packets before the sound) and `packet` (frames in each one), in JSON |
| `power_decode(place, size) -> answer` | the samples of a packet. None: it is damaged |

The signature of such a format is at 28, where the first packet is.

In Rust, `code/decoder` does all this: a plugin implements `Decoder` or `Packets`.

## Visualizations

`effects.json` lists the effects: an `id` that no other plugin has, a `name`, its translations in `names`, and a
`shader`. The names are also the `offers` of `plugin.json`.

A shader is a file in GLSL, for OpenGL 3.1, with three functions:

| | |
| --- | --- |
| `float fade()` | what is left of the picture before, after 1/60 second |
| `vec2 origin(vec2 p)` | where the light of this place was in the picture before |
| `vec3 paint(vec2 p)` | the light that is added |

They can use all that is in
[`common.glsl`](https://github.com/power-llama/power-llama/blob/develop/src/visuals/shaders/common.glsl): the sound, the
time, colors and noise. `pictures` gives an effect up to four pictures (PNG or JPEG, 4096 pixels at most on a side):
`{ "llama": "llama.png" }` is `uniform sampler2D llama;` in the shader, with its origin at the bottom left.

## Build

`code/build.py` compiles the plugins of formats, with Rust, and gathers the licenses of what they contain. Then `build.py` needs
Python 3.11 or later, and nothing else. It checks the descriptions, then writes the packages and the
catalog, which go in the same commit:

```bash
code/build.py
./build.py --write
```

The same files give the same package on every computer, which lets the CI check them.

## License

[MIT](LICENSE), like the program, unless a plugin says otherwise.
