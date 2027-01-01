#!/usr/bin/env python3
"""Compiles the plugins of formats, sources, effects and pictures, and puts the result with the licenses of what it contains in `plugins/`.

    code/build.py            writes plugins/ID/decoder.wasm, source.wasm, effects.wasm or pictures.wasm, and NOTICES.txt
    code/build.py --check    says whether those that are there come from this code

It needs Rust, installed with rustup, and Python 3.11 or later. The same code gives the same files on every
computer: the version of Rust is in rust-toolchain.toml, and no path of this computer stays in them.
"""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

CODE = Path(__file__).resolve().parent
PLUGINS = CODE.parent / "plugins"
TARGET = "wasm32-unknown-unknown"
LICENSE = re.compile(r"(licen[cs]e|copying|notice)", re.I)
LINE = "=" * 80
# By kind: the file with the code.
MODULES = {"formats": "decoder.wasm", "sources": "source.wasm", "effects": "effects.wasm",
           "pictures": "pictures.wasm"}


def run(*command, **options):
    result = subprocess.run(command, cwd=CODE, stdout=subprocess.PIPE, encoding="utf-8", **options)
    if result.returncode != 0:
        sys.exit(f"Failed: {' '.join(command)}")
    return result.stdout


def compile_all():
    home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    sysroot = run("rustc", "--print", "sysroot").strip()
    places = {CODE: "code", home: "cargo", sysroot: "rust"}
    flags = [f"--remap-path-prefix={place}={name}" for place, name in places.items()]
    environment = os.environ | {"CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags)}
    run("cargo", "build", "--locked", "--release", "--target", TARGET, env=environment)


def license_texts(package):
    folder = Path(package["manifest_path"]).parent
    files = sorted(path for path in folder.iterdir() if LICENSE.match(path.name) and path.is_file())
    # Of a choice, the shortest one.
    files = [path for path in files if "MIT" in path.name] or files
    files = files or [path for path in [CODE / "licenses" / f"{package['name']}.txt"] if path.exists()]
    if not files:
        sys.exit(f"{package['name']} has no license: add it to code/licenses/")
    return [path.read_text(encoding="utf-8").strip() for path in files]


def notices(plugin, packages):
    """The licenses of the crates in a plugin, and of the standard library of Rust."""
    tree = run("cargo", "tree", "--locked", "-p", plugin, "--target", TARGET,
               "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}")
    linked = sorted({tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()})
    parts = [f"What the plugin {plugin} contains, besides its own code."]
    for name, version in linked:
        package = packages[name, version.removeprefix("v")]
        if package["source"] is None:
            continue
        title = f"{name} {version}, {package['license']}\n{package['repository']}"
        parts.append("\n\n".join([f"{LINE}\n{title}\n{LINE}", *license_texts(package)]))
    rust = (CODE / "licenses" / "rust.txt").read_text(encoding="utf-8").strip()
    parts.append(f"{LINE}\nThe standard library of Rust, MIT OR Apache-2.0\nhttps://github.com/rust-lang/rust\n{LINE}\n\n{rust}")
    return "\n\n".join(parts) + "\n"


def main():
    check = sys.argv[1:] == ["--check"]
    if sys.argv[1:] and not check:
        sys.exit(__doc__)
    compile_all()
    metadata = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1"))
    packages = {(package["name"], package["version"]): package for package in metadata["packages"]}
    different = []
    for description in sorted(PLUGINS.glob("*/plugin.json")):
        folder = description.parent
        name = MODULES.get(json.loads(description.read_text(encoding="utf-8"))["kind"])
        if name is None:
            continue
        module = CODE / "target" / TARGET / "release" / f"{folder.name.replace('-', '_')}.wasm"
        files = {
            name: module.read_bytes(),
            "NOTICES.txt": notices(folder.name, packages).encode(),
        }
        for name, data in files.items():
            path = folder / name
            if path.exists() and path.read_bytes() == data:
                continue
            different.append(path.relative_to(CODE.parent).as_posix())
            if not check:
                path.write_bytes(data)
    if check and different:
        sys.exit(f"Not what this code gives: {', '.join(different)}")
    print("written: " + ", ".join(different) if different else "all is right")


if __name__ == "__main__":
    main()
