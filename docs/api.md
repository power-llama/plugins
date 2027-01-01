# The interface of plugins

What a plugin of [Power Llama](https://github.com/power-llama/power-llama) is made of, and what the program asks of it.

It is not stable yet: a plugin that works today may need changes for a later version of the program.

- [Start from an example](#start-from-an-example)
- [The package](#the-package)
- [plugin.json](#pluginjson)
- [The code](#the-code): what is the same for all kinds
- One section for each kind: [formats](#formats), [sources](#sources), [effects](#effects), [pictures](#pictures),
  [visualizations](#visualizations)
- [Versions of the interface](#versions-of-the-interface)

## Start from an example

The same empty plugin in three languages: an effect that changes the volume, with one parameter. Each folder is a whole
project, that needs nothing else of this repository. Copy it, and its README says how to build it.

| | |
| --- | --- |
| [`examples/rust`](../examples/rust) | Rust |
| [`examples/go`](../examples/go) | Go, with TinyGo |
| [`examples/assemblyscript`](../examples/assemblyscript) | AssemblyScript, which looks like TypeScript |

Any language that compiles to WebAssembly without asking anything of the program will do.

To make it yours, change the `id`, the `name` and the `description` in `plugin/plugin.json`. For another kind of plugin, also change
the `kind` and the `interface`, the name of the `.wasm` file, and the functions: those of each kind are below.

To try a plugin, open its `.llama` file with Power Llama, drop it on the window, or give it on the command line. An effect is then
on the page `Effects` of the preferences. Opening the file again installs it again, even with the same version.

## The package

A plugin is a zip file whose name ends with `.llama`, with `plugin.json` at its root, not in a folder. The rest depends on its
kind:

| Kind | Code | Other files |
| --- | --- | --- |
| `formats` | `decoder.wasm` | |
| `sources` | `source.wasm` | `source.json`, `texts/en.json` |
| `effects` | `effects.wasm` | `effects.json`, `texts/en.json` |
| `pictures` | `pictures.wasm` | pictures |
| `visualizations` | | `effects.json`, shaders, pictures |

The package has 64 MB at most, and so has each of its files once unpacked. `plugin.json` has 64 KB at most.

## plugin.json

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
| `id` | lower case letters, digits and dashes, 40 at most, and a letter first. It never changes: a plugin with the same one takes the place of the other |
| `name`, `description` | in English |
| `kind` | `visualizations`, `formats`, `sources`, `effects` or `pictures` |
| `version` | `X.Y.Z`. Each change that is published needs a new one |
| `license` | its name, shown to the user |
| `interface` | the first [version of the interface](#versions-of-the-interface) that suits the plugin. Older programs do not install it |
| `formats` | for this kind only: what it plays. `signatures` are bytes, in hexadecimal, at a place of the first 2048 bytes of a file; one is enough. They win over the extension. `types` are the MIME types that desktops give to these files |
| `servers` | for the sources only: those that the program asks for the plugin, shown before it is installed. `example.com`, or `*.example.com` for all that is below |
| `offers` | for the other kinds: the names of what it brings |
| `translations` | by code of a language, such as `fr` or `zh-Hans`: its `name`, `description` and `offers`. The others see English |

## The code

It is WebAssembly, the same file for all systems. The program compiles it when it installs the plugin.

- It imports nothing: a module that asks for a function, even of WASI, does not start. It has no file, no network, no clock and
  nothing random.
- It exports its `memory`, which has 1 GB at most, and the functions of its kind.
- The program only calls these functions. `_initialize` and `_start`, which some compilers write, are never called. The `start`
  section of WebAssembly runs.
- Each function has a time to answer, and the plugin is stopped after that. A plugin that was stopped, or that failed, is not
  called again: the program goes on without it, or starts a new copy, with a new memory.

Sizes, places and numbers are `i32`, unless a type is written. Texts are in UTF-8. Samples are `f32`, in little-endian as all
numbers in WebAssembly.

### Giving and answering

All kinds except effects and visualizations exchange texts and data in the memory of the plugin:

| | |
| --- | --- |
| `power_alloc(size) -> place` | a place where the program writes what it gives. The plugin then owns it: it frees it once it served |

An *answer* is an `i64`: a place in the memory in the high half, and a size in bytes in the low half. What is there must stay right
until the next call. It has 16 MB at most.

In Rust:

```rust
use std::cell::RefCell;

thread_local! {
    static ANSWER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
extern "C" fn power_alloc(size: usize) -> *mut u8 {
    Box::into_raw(vec![0_u8; size].into_boxed_slice()).cast()
}

/// Takes what the program wrote, and frees it once it served.
unsafe fn take(place: *mut u8, size: usize) -> Vec<u8> {
    unsafe { Vec::from_raw_parts(place, size, size) }
}

/// Keeps the bytes until the next answer.
fn answer(bytes: Vec<u8>) -> u64 {
    let answer = (bytes.as_ptr() as u64) << 32 | bytes.len() as u64;
    ANSWER.set(bytes);
    answer
}
```

In Go, where `power_alloc` is the first function that the program calls, and so prepares Go:

```go
import "unsafe"

//go:linkname initialize _initialize
func initialize()

var (
	ready bool
	// What the program writes, until the plugin takes it: Go would free it.
	given = map[uintptr][]byte{}
	last  []byte
)

//export power_alloc
func alloc(size uint32) uintptr {
	if !ready {
		ready = true
		initialize()
	}
	// One more byte: an empty one has no place.
	bytes := make([]byte, size+1)
	place := uintptr(unsafe.Pointer(&bytes[0]))
	given[place] = bytes[:size]
	return place
}

// Takes what the program wrote.
func take(place uintptr) []byte {
	bytes := given[place]
	delete(given, place)
	return bytes
}

// Keeps the bytes until the next answer.
func answer(bytes []byte) uint64 {
	last = bytes
	if len(bytes) == 0 {
		return 0
	}
	return uint64(uintptr(unsafe.Pointer(&bytes[0])))<<32 | uint64(len(bytes))
}
```

In AssemblyScript:

```ts
let last = new ArrayBuffer(0);

export function power_alloc(size: i32): usize {
  return heap.alloc(size);
}

/** Takes what the program wrote, and frees it. */
function take(place: usize, size: i32): ArrayBuffer {
  const bytes = new ArrayBuffer(size);
  memory.copy(changetype<usize>(bytes), place, size);
  heap.free(place);
  return bytes;
}

/** Keeps the bytes until the next answer. */
function answer(bytes: ArrayBuffer): u64 {
  last = bytes;
  return ((changetype<usize>(bytes) as u64) << 32) | (bytes.byteLength as u64);
}
```

With these, a function of a plugin of pictures is, in Rust:

```rust
#[unsafe(no_mangle)]
unsafe extern "C" fn power_picture(place: *mut u8, size: usize) -> u64 {
    let _moment = unsafe { take(place, size) };
    answer(br#"{"picture":"1.jpg"}"#.to_vec())
}
```

## Formats

`decoder.wasm` reads whole files, of 128 MB at most. Each file that is opened has a copy of its own, also when the program only
wants its title. It has ten seconds for `power_open`, `power_bank` and `power_song`, and two for the rest.

| | |
| --- | --- |
| `power_open(place, size) -> answer` | takes a whole file, and says what it is, in JSON |
| `power_bank(place, size) -> answer` | only if it plays with a sound bank: takes one before the sound, and answers `{}` |
| `power_render() -> answer` | the next samples: `f32`, one for each channel, then those of the next frame, for about a thousand frames. None is the end |
| `power_seek(frame: i64) -> i64` | gets closer to a frame, in a few milliseconds, and says where it is. The program calls it until it is there, and gives up when it stays at the same place |

A file may have several songs, which never end by themselves. Its plugin also exports, since the interface 5:

| | |
| --- | --- |
| `power_song(number: i32) -> answer` | goes to the start of a song, from 1, or for 0 of the one that the file names. Answers its `number`, the `count` of the songs of the file, the `artist` and the `copyright`, in JSON |

The program calls it just after `power_open`, and gives each song a line in the playlist. `frames` stays unknown: the program ends
the songs after the durations that the user has.

`power_open` answers `{"rate": 48000, "channels": 2}`, with what it knows of `frames` (the whole length), `title`, `samples` and
`instruments` (lists of names), and `needs_bank`. There are 8 channels at most. Any answer in JSON can be `{"error": "why"}` instead.

The program reads Ogg files itself, also from the Internet. For their sound, a plugin exports instead:

| | |
| --- | --- |
| `power_packets(place, size) -> answer` | takes the first packet, and starts again from there. Answers `rate`, `channels`, `headers` (packets before the sound) and `packet` (frames in each one), in JSON |
| `power_decode(place, size) -> answer` | the samples of a packet. None: it is damaged |

The signature of such a format is at 28, where the first packet is.

In this repository, [`code/decoder`](../code/decoder/src/lib.rs) does all this in Rust: a plugin implements `Decoder` or `Packets`.

## Sources

A source finds things to play: radios, or files kept online. It never reaches the network: it says what to ask, and
the program asks for it, only the `servers` of its description, in `https`.

`source.wasm` has two seconds for each answer:

| | |
| --- | --- |
| `power_ask(place, size) -> answer` | takes a question, in JSON, and says what to do |
| `power_answer(head, size, body, size) -> answer` | takes what a server answered to the last request, and says what to do next |
| `power_played(place, size) -> answer` | only if the service wants to know what plays: takes the `id` of an item, and gives a request, whose answer is not read. It may come between a request and its answer |

A question is `{"search": "jazz", "filters": {"genre": "rap"}, "folder": null}`. A new one replaces the one before, even without
its answer. The plugin remembers what it wants from one to the next, as long as its window is open. The answer is one of:

| | |
| --- | --- |
| `{"request": {...}}` | `addresses` that give the same thing: the program tries three at most, in any order, until one answers well. `method` is `GET`, `POST`, `PROPFIND`, `REPORT` or `SEARCH`; `headers` and `body` are optional, and some headers are for the program, such as `Host`, `Cookie` and `Authorization`: a request with one of them is not sent. 50 requests at most for a question |
| `{"items": [...]}` | what was found. Each one has an `id` for the plugin, a `name`, `details` shown at the right, and an `address` to play, on any server. With `"folder": true`, it is opened instead: its `id` is the `folder` of the next question |
| `{"error": "why"}` | in English |

The head of an answer is `{"status": 200, "headers": {}}`, with the names of the headers in lower case. Without a `status`, no server
answered. The body has 4 MB at most. Redirections are not followed. A folder can be added with all those below: another copy of
the plugin then lists them, one after the other.

`source.json` is what the window has: `filters`, each one with an `id` and the identifiers of its `choices`, `sorted` by name or
not; and a `link` to the page of the service, with a `name` and an `address`.

`texts/en.json` has the words: `title`, `search` for the field of the text, without which there is none, and for each filter its `id`
(what keeps everything) and `ID-CHOICE`. Each language of `translations` has the same file.

In this repository, [`code/source`](../code/source/src/lib.rs) does all this in Rust: a plugin implements `Source`.

## Effects

Effects change the sound, before the equalizer. The user chooses those that are applied, their order and their parameters.

`effects.json` lists the `effects`: an `id`, and `parameters`. Each of these has an `id`, a `min`, a `max`, a `step`, a
`default` and a `unit`, which may be left out. An effect has 32 parameters at most.

`texts/en.json` has the name of each effect under its `id`, and those of its parameters under `ID-PARAMETER`. Each language of
`translations` has the same file. `offers` has the names of the effects, in the same order.

Each effect that is applied has a copy of `effects.wasm` of its own. No `power_alloc` nor answers here:

| | |
| --- | --- |
| `power_start(effect: i32, rate: i32, channels: i32) -> place` | the first call. `effect` is its place in `effects.json`. Gives a place for 256 frames of `f32` samples, which never moves, or 0 if it has nothing to do with this sound |
| `power_set(parameter: i32, value: f32)` | `parameter` is its place in `parameters`. All of them come before the first sound, then those that change |
| `power_process(frames: i32)` | changes the samples that the program wrote there: one for each channel, then those of the next frame. 256 frames at most, and any number below |
| `power_reset()` | what comes next is from elsewhere in the file: forget the sound |

Another rate or number of channels starts another copy. The program first tries it with silence, then calls `power_reset`.

This runs while the sound plays, a few milliseconds before it is heard: `power_process` must always take about the same time, and not allocate. An effect that fails, gives something that is
not a number, or takes more than half of the time of the sound is turned off, and the user is told. Beware of
numbers that are too small to be heard, at the end of an echo: processors are very slow with them.

In this repository, [`code/effect`](../code/effect/src/lib.rs) does all this in Rust: an effect implements `Effect`.

## Pictures

They take the place of the llama of the program on the splash screen. The plugin chooses one at each start, and the program only
shows it: what happens on which day, and where, is in the plugin.

`pictures.wasm` has half a second to answer:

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

## Visualizations

`effects.json` lists the effects: an `id` that no other plugin has, a `name`, its translations in `names`, and a
`shader`. The names are also the `offers` of `plugin.json`.

This kind has no WebAssembly. A shader is a file in GLSL, for OpenGL 3.1, with three functions:

| | |
| --- | --- |
| `float fade()` | what is left of the picture before, after 1/60 second |
| `vec2 origin(vec2 p)` | where the light of this place was in the picture before |
| `vec3 paint(vec2 p)` | the light that is added |

They can use all that is in
[`common.glsl`](https://github.com/power-llama/power-llama/blob/develop/src/visuals/shaders/common.glsl): the sound, the
time, colors and noise. `pictures` gives an effect up to four pictures (PNG or JPEG, 4096 pixels at most on a side):
`{ "llama": "llama.png" }` is `uniform sampler2D llama;` in the shader, with its origin at the bottom left.

## Versions of the interface

The `interface` of `plugin.json` is the first one that has all that the plugin uses.

| | |
| --- | --- |
| 1 | visualizations |
| 2 | formats |
| 3 | sources |
| 4 | effects |
| 5 | formats: files with several songs, `power_song` |
| 6 | pictures |
