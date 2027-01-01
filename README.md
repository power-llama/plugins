# Plugins of Power Llama

What most people do not need in [Power Llama](https://github.com/power-llama/power-llama), an audio player, and
that others add on demand: visualizations, formats, sources, effects and pictures.

| Plugin | |
| --- | --- |
| [`llamas`](plugins/llamas) | more llamas for the splash screen, some of them for holidays |
| [`midi`](plugins/midi) | MIDI files, with a sound bank |
| [`modules`](plugins/modules) | the music of trackers: MOD, S3M, XM and IT |
| [`radios`](plugins/radios) | Internet radios, from the directory Radio Browser |
| [`sid`](plugins/sid) | SID files, the music of the Commodore 64 |
| [`sound-effects`](plugins/sound-effects) | a reverb and a compressor, applied to the sound |
| [`speex`](plugins/speex) | Speex, a format for voices, in files and streams |
| [`visualizations`](plugins/visualizations) | eight effects that follow the music |

Only ours are planned for now: the interface may still change. It will be documented for
everyone once it is stable.

## Files

| | |
| --- | --- |
| `plugins/ID/` | a plugin: `plugin.json`, and its files. Its own `LICENSE` if it is not that of the repository |
| `code/` | the Rust code of the plugins of formats, sources, effects and pictures, with its tests: `check` runs what is in `plugins/` |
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
| `servers` | for the sources only: those that the program asks for the plugin, shown before it is installed. `example.com`, or `*.example.com` for all that is below |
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

A file may have several songs, which never end by themselves. Its plugin also exports, since the interface 5:

| | |
| --- | --- |
| `power_song(number: i32) -> answer` | goes to the start of a song, from 1, or for 0 of the one that the file names. Answers its `number`, the `count` of the songs of the file, the `artist` and the `copyright`, in JSON |

The program calls it just after `power_open`, and gives each song a line in the playlist. `frames` stays unknown: the program ends
the songs after the durations that the user has.

`power_open` answers `{"rate": 48000, "channels": 2}`, with what it knows of `frames` (the whole length), `title`, `samples` and
`instruments` (lists of names), and `needs_bank`. Any answer in JSON can be `{"error": "why"}` instead.

The program reads Ogg files itself, also from the Internet. For their sound, a plugin exports instead:

| | |
| --- | --- |
| `power_packets(place, size) -> answer` | takes the first packet, and starts again from there. Answers `rate`, `channels`, `headers` (packets before the sound) and `packet` (frames in each one), in JSON |
| `power_decode(place, size) -> answer` | the samples of a packet. None: it is damaged |

The signature of such a format is at 28, where the first packet is.

In Rust, `code/decoder` does all this: a plugin implements `Decoder` or `Packets`.

## Sources

A source finds things to play: radios, or files kept online. It never reaches the network: it says what to ask, and
the program asks for it, only the `servers` of its description, in `https`.

`source.wasm` follows the rules of the formats above, with two seconds for each answer. It exports its `memory`, `power_alloc`, and:

| | |
| --- | --- |
| `power_ask(place, size) -> answer` | takes a question, in JSON, and says what to do |
| `power_answer(head, size, body, size) -> answer` | takes what a server answered to the last request, and says what to do next |
| `power_played(place, size) -> answer` | only if the service wants to know what plays: takes the `id` of an item, and gives a request, whose answer is not read. It may come between a request and its answer |

A question is `{"search": "jazz", "filters": {"genre": "rap"}, "folder": null}`. A new one replaces the one before, even without
its answer. The plugin remembers what it wants from one to the next, as long as its window is open. The answer is one of:

| | |
| --- | --- |
| `{"request": {...}}` | `addresses` that give the same thing: the program tries three at most, in any order, until one answers well. `method` is `GET`, `POST`, `PROPFIND`, `REPORT` or `SEARCH`; `headers` and `body` are optional. 50 at most for a question |
| `{"items": [...]}` | what was found. Each one has an `id` for the plugin, a `name`, `details` shown at the right, and an `address` to play, on any server. With `"folder": true`, it is opened instead: its `id` is the `folder` of the next question |
| `{"error": "why"}` | in English |

The head of an answer is `{"status": 200, "headers": {}}`, with the names of the headers in lower case. Without a `status`, no server
answered. The body has 4 MB at most. Redirections are not followed. A folder can be added with all those below: another copy of
the plugin then lists them, one after the other.

`source.json` is what the window has: `filters`, each one with an `id` and the identifiers of its `choices`, `sorted` by name or
not; and a `link` to the page of the service, with a `name` and an `address`.

`texts/en.json` has the words: `title`, `search` for the field of the text, without which there is none, and for each filter its `id`
(what keeps everything) and `ID-CHOICE`. Each language of `translations` has the same file.

In Rust, `code/source` does all this: a plugin implements `Source`.

## Effects

Effects change the sound, before the equalizer. The user chooses those that are applied, their order and their parameters.

`effects.json` lists the `effects`: an `id`, and `parameters`. Each of these has an `id`, a `min`, a `max`, a `step`, a
`default` and a `unit`, which may be left out. `texts/en.json` has the name of each effect under its `id`, and those of
its parameters under `ID-PARAMETER`. Each language of `translations` has the same file. `offers` has the names of the
effects, in the same order.

`effects.wasm` follows the rules of the formats above. Each effect that is applied has a copy of its own, with its `memory`:

| | |
| --- | --- |
| `power_start(effect: i32, rate: i32, channels: i32) -> place` | the first call. `effect` is its place in `effects.json`. Gives a place for 256 frames of `f32` samples, which never moves, or 0 if it has nothing to do with this sound |
| `power_set(parameter: i32, value: f32)` | `parameter` is its place in `parameters`. All of them come before the first sound, then those that change |
| `power_process(frames: i32)` | changes the samples that the program wrote there: one for each channel, then those of the next frame. 256 frames at most, and any number below |
| `power_reset()` | what comes next is from elsewhere in the file: forget the sound |

Another rate or number of channels starts another copy. This runs while the sound plays, a few milliseconds before it is
heard: `power_process` must always take about the same time, and not allocate. An effect that fails, gives something that is
not a number, or takes more than half of the time of the sound is turned off, and the user is told. Beware of
numbers that are too small to be heard, at the end of an echo: processors are very slow with them.

In Rust, `code/effect` does all this: an effect implements `Effect`.

## Pictures

They take the place of the llama of the program on the splash screen. The plugin chooses one at each start, and the program only
shows it: what happens on which day, and where, is in the plugin.

`pictures.wasm` follows the rules of the formats above, with half a second to answer. It exports its `memory`, `power_alloc`, and:

| | |
| --- | --- |
| `power_picture(place, size) -> answer` | takes the moment, in JSON, and answers `{"picture": "1.jpg"}`, a file of the plugin, or `{"picture": null}` for the llama of the program |

The moment is:

| | |
| --- | --- |
| `date`, `time` | `2026-12-24` and `18:30:00`, where the user is |
| `language` | that of the interface, such as `fr` or `zh-Hans` |
| `locale` | that of the system, with its country, such as `en-US` or `en-GB`. It may have a script, as `zh-Hans-CN`, or be `null` |
| `zone` | the time zone, such as `Europe/Paris`, or `null`. It tells the hemisphere |
| `chance` | a number from 0 to 4294967295, another one each time, to draw at random |

Pictures are JPEG files of 1280 x 720 pixels. The name and the version of the program are written over the bottom left corner. Any
error, or a picture that cannot be read, shows the llama of the program.

### Adding a llama

In `plugins/llamas`, with a new version in `plugin.json`:

- an ordinary one is the next number, such as `2.jpg`. Count it in `ORDINARY`, in `code/llamas/src/lib.rs`. They are all drawn at
  random, with that of the program;
- a special one has the name of its event, such as `christmas.jpg`, and a line in `EVENTS`, in the same file: its days, both
  included, its hemisphere and its locales, if they matter. It is always shown then, and never otherwise. When two events fall on
  the same day, one of them is drawn.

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

`code/build.py` compiles the plugins of formats, sources, effects and pictures, with Rust, and gathers the licenses of what they contain. Then `build.py` needs
Python 3.11 or later, and nothing else. It checks the descriptions, then writes the packages and the
catalog, which go in the same commit:

```bash
code/build.py
./build.py --write
```

The same files give the same package on every computer, which lets the CI check them.

## License

[MIT](LICENSE), like the program, unless a plugin says otherwise: [`sid`](plugins/sid) is under the
[GPL](plugins/sid/LICENSE), version 3 or later, as the emulation of the sound chip that it uses.
