# My effect, in AssemblyScript

An empty plugin for [Power Llama](https://github.com/power-llama/power-llama): an effect that changes the volume. The
functions are explained in the [documentation of plugins](https://github.com/power-llama/plugins/blob/main/docs/api.md).

It needs [Node.js](https://nodejs.org/), which brings [AssemblyScript](https://www.assemblyscript.org/):

```bash
npm install
```

## Build

```bash
npm run build
```

In `package.json`, `--use abort=` is needed: otherwise the module asks for a function `abort`, that the program does not give
to plugins.

Then pack the content of `plugin/`, here with `zip`. Any other tool will do, with `plugin.json` at the root of the zip file:

```bash
(cd plugin && zip -r ../my-effect.llama .)
```

Open `my-effect.llama` with Power Llama to install it, then turn the effect on in the page `Effects` of the preferences.

Tried with AssemblyScript 0.28 and Node.js 20.
