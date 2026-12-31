# Plugins of Power Llama

What most people do not need in [Power Llama](https://github.com/power-llama/power-llama), an audio player, and
that others add on demand: visualizations, formats, sources, effects and pictures.

| Plugin | |
| --- | --- |
| [`visualizations`](plugins/visualizations) | eight effects that follow the music |

Only ours are planned for now: the interface may still change. It will be documented for
everyone once it is stable.

## Files

| | |
| --- | --- |
| `plugins/ID/` | a plugin: `plugin.json`, and its files. Its own `LICENSE` if it is not that of the repository |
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
  "interface": 1,
  "license": "MIT",
  "formats": [
    {
      "name": "Impulse Tracker",
      "extensions": ["it"],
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
| `formats` | for this kind only: what it plays. `signatures` are bytes, in hexadecimal, at a place of the first 2048 bytes of a file; one is enough. They win over the extension |
| `offers` | for the other kinds: the names of what it brings |
| `translations` | by code of a language, such as `fr` or `zh-Hans`: its `name`, `description` and `offers`. The others see English |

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

`build.py` needs Python 3.11 or later, and nothing else. It checks the descriptions, then writes the packages and the
catalog, which go in the same commit:

```bash
./build.py --write
```

The same files give the same package on every computer, which lets the CI check them.

## License

[MIT](LICENSE), like the program, unless a plugin says otherwise.
