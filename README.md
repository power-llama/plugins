# Plugins of Power Llama

What most people do not need in [Power Llama](https://github.com/power-llama/power-llama), an audio player, and
that others add on demand: visualizations, formats, sources, effects and pictures.

There is no plugin yet, and only ours are planned for now: the interface may still change. It will be documented for
everyone once it is stable.

## Files

| | |
| --- | --- |
| `plugins/ID/` | a plugin: `plugin.json`, and its files. Its own `LICENSE` if it is not that of the repository |
| `packages/ID-VERSION.zip` | what players download. Written by `build.py` |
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

## Build

`build.py` needs Python 3.11 or later, and nothing else. It checks the descriptions, then writes the packages and the
catalog, which go in the same commit:

```bash
./build.py --write
```

The same files give the same package on every computer, which lets the CI check them.

## License

[MIT](LICENSE), like the program, unless a plugin says otherwise.
