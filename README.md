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

[`docs/api.md`](docs/api.md) says what a plugin can do and how to write one, with an empty project in
[Rust](examples/rust), [Go](examples/go) and [AssemblyScript](examples/assemblyscript) to start from. The interface may
still change: this page follows it. Until it is stable, the list above only takes our plugins, but a file `.llama` from anywhere
can be installed.

## Files

| | |
| --- | --- |
| `plugins/ID/` | a plugin: `plugin.json`, and its files. Its own `LICENSE` if it is not that of the repository |
| `code/` | the Rust code of the plugins of formats, sources, effects and pictures, with its tests: `check` runs what is in `plugins/` |
| `docs/api.md` | the interface between the program and the plugins |
| `examples/` | empty plugins, as their authors would have them: nothing here builds nor publishes them |
| `packages/ID-VERSION.llama` | what players download: a zip file with a name of its own, that Power Llama installs when it opens it. Written by `build.py` |
| `catalog.json` | the list that players read, with the size and the SHA-256 of each package. Written by `build.py` |

Players read `catalog.json` and `packages/` on the branch `main`: a merge publishes. These names and the fields of
[`plugin.json`](docs/api.md#pluginjson) are promises to the versions already installed.

## Adding a llama

In `plugins/llamas`, with a new version in `plugin.json`:

- an ordinary one is the next number, such as `2.jpg`. Count it in `ORDINARY`, in `code/llamas/src/lib.rs`. They are all drawn at
  random, with that of the program;
- a special one has the name of its event, such as `christmas.jpg`, and a line in `EVENTS`, in the same file: its days, both
  included, its hemisphere and its locales, if they matter. It is always shown then, and never otherwise. When two events fall on
  the same day, one of them is drawn.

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
