#!/usr/bin/env python3
"""Checks the plugins, their packages and the catalog.

    ./build.py            says what is wrong or not up to date
    ./build.py --write    writes the packages, and catalog.json

It needs Python 3.11 or later, and nothing else.
"""

import argparse
import hashlib
import io
import json
import re
import struct
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
# The last version of the interface: INTERFACE, in src/plugins/package.rs of the program.
INTERFACE = 6
KINDS = ["visualizations", "formats", "sources", "effects", "pictures"]
# As the program checks them.
ID = re.compile(r"[a-z][a-z0-9-]{0,39}")
VERSION = re.compile(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)")
EXTENSION = re.compile(r"[a-z0-9]+")
TYPE = re.compile(r"[a-z]+/[a-z0-9.+-]+")
# Also a variable in the shader.
PICTURE = re.compile(r"[a-z][a-z0-9_]*")
MOST_PICTURES = 4
MOST_PARAMETERS = 32
# Width and height of a picture of the splash screen.
SPLASH = (1280, 720)
BYTES = re.compile(r"([0-9a-f]{2})+")
# How much of a file the program reads to recognize it.
START = 2048
TEXTS = ["name", "description", "version", "license"]
FIELDS = {"id", "kind", "interface", "formats", "offers", "servers", "translations", *TEXTS}
# By kind: the file with the code, and the first version of the interface that has it.
MODULES = {"formats": ("decoder.wasm", 2), "sources": ("source.wasm", 3), "effects": ("effects.wasm", 4),
           "pictures": ("pictures.wasm", 6)}
# `example.com`, or `*.example.com` for all that is below: never a whole domain such as `*.com`.
SERVER = re.compile(r"(\*\.)?([a-z0-9-]+\.)+[a-z]{2,}")
WORD = re.compile(r"[A-Za-z0-9-]+")
LANGUAGE = re.compile(r"[a-z]{2,3}(-[A-Z][a-z]{3})?(-[A-Z]{2})?")


def is_text(value):
    return isinstance(value, str) and value.strip() == value != ""


def is_number(value):
    return isinstance(value, int) and not isinstance(value, bool)


def problems(plugin, folder):
    """What is wrong in a description."""
    if not isinstance(plugin, dict):
        yield "it must be an object"
        return
    for field in sorted(plugin.keys() - FIELDS):
        yield f"{field} is unknown"
    if plugin.get("id") != folder or not ID.fullmatch(folder):
        yield "id must be the name of the folder: lower case letters, digits and dashes"
    if plugin.get("kind") not in KINDS:
        yield f"kind must be one of {', '.join(KINDS)}"
    for field in TEXTS:
        if not is_text(plugin.get(field)):
            yield f"{field} must be a text"
    if not VERSION.fullmatch(str(plugin.get("version"))):
        yield "version must be X.Y.Z"
    interface = plugin.get("interface")
    if not is_number(interface) or not 1 <= interface <= INTERFACE:
        yield f"interface must be a number from 1 to {INTERFACE}"
    offers = plugin.get("offers", [])
    if not isinstance(offers, list) or not all(map(is_text, offers)):
        yield "offers must be a list of names"
    yield from translation_problems(plugin.get("translations", {}), offers)
    servers = plugin.get("servers", [])
    if not isinstance(servers, list) or not all(isinstance(s, str) and SERVER.fullmatch(s) for s in servers):
        yield "servers must be a list of names, such as example.com or *.example.com"
    elif (plugin.get("kind") == "sources") != bool(servers):
        yield "servers is for the plugins of sources, which need it"
    formats = plugin.get("formats", [])
    if not isinstance(formats, list) or not all(isinstance(f, dict) for f in formats):
        yield "formats must be a list of objects"
        return
    if (plugin.get("kind") == "formats") != bool(formats):
        yield "formats is for the plugins of this kind, which need it"
    for format in formats:
        yield from format_problems(format)


def translation_problems(translations, offers):
    if not isinstance(translations, dict):
        yield "translations must be an object"
        return
    for language, texts in translations.items():
        if not LANGUAGE.fullmatch(language) or not isinstance(texts, dict):
            yield f"translations: {language} must be the code of a language, with an object"
            continue
        if texts.keys() - {"name", "description", "offers"}:
            yield f"translations: {language} has something unknown"
        if not is_text(texts.get("name")) or not is_text(texts.get("description")):
            yield f"translations: {language} needs a name and a description"
        names = texts.get("offers", [])
        if not isinstance(names, list) or not all(map(is_text, names)):
            yield f"translations: the offers of {language} must be a list of names"
        elif isinstance(offers, list) and len(names) != len(offers):
            yield f"translations: {language} must have as many offers as in English"


def format_problems(format):
    name = format.get("name")
    if not is_text(name):
        yield "a format has no name"
    extensions = format.get("extensions")
    if not isinstance(extensions, list) or not extensions:
        yield f"{name}: extensions must be a list"
    elif not all(isinstance(e, str) and EXTENSION.fullmatch(e) for e in extensions):
        yield f"{name}: extensions are in lower case, without a dot"
    types = format.get("types", [])
    if not isinstance(types, list) or not all(isinstance(t, str) and TYPE.fullmatch(t) for t in types):
        yield f"{name}: types must be a list of MIME types"
    signatures = format.get("signatures", [])
    if not isinstance(signatures, list) or not all(isinstance(s, dict) for s in signatures):
        yield f"{name}: signatures must be a list of objects"
        return
    for signature in signatures:
        at, data = signature.get("at"), signature.get("bytes")
        if not isinstance(data, str) or not BYTES.fullmatch(data):
            yield f"{name}: bytes must be in hexadecimal, in lower case"
        elif not is_number(at) or at < 0 or at + len(data) // 2 > START:
            yield f"{name}: a signature must be in the first {START} bytes"


def effect_problems(plugin, folder):
    """What is wrong in the effects of a plugin of visualizations."""
    try:
        effects = json.loads((folder / "effects.json").read_text(encoding="utf-8"))["effects"]
        ids = [effect["id"] for effect in effects]
        names = [effect["name"] for effect in effects]
        shaders = [effect["shader"] for effect in effects]
        pictures = [effect.get("pictures", {}) for effect in effects]
        translations = [effect.get("names", {}) for effect in effects]
        files = shaders + [file for some in pictures for file in some.values()]
        missing = [file for file in files if not (folder / file).is_file()]
    except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
        yield f"effects.json: {error!r}"
        return
    if not ids or len(set(ids)) < len(ids) or not all(ID.fullmatch(id) for id in ids):
        yield "effects.json: each effect needs an id of its own"
    if names != plugin.get("offers"):
        yield "offers must be the names of the effects, in the same order"
    if not all(is_text(name) for some in translations for name in some.values()):
        yield "effects.json: names must be texts"
    for file in missing:
        yield f"{file} is missing"
    for some in pictures:
        if len(some) > MOST_PICTURES or not all(map(PICTURE.fullmatch, some)):
            yield f"effects.json: {MOST_PICTURES} pictures at most, named as variables"


def code_problems(plugin, folder):
    """What is wrong in the code of a plugin."""
    name, interface = MODULES[plugin["kind"]]
    module = folder / name
    if not module.is_file() or not module.read_bytes().startswith(b"\0asm"):
        yield f"{name} is missing: run code/build.py"
    if plugin["interface"] < interface:
        yield f"plugins of {plugin['kind']} need the interface {interface}"


def source_problems(plugin, folder):
    """What is wrong in the window of a source, and in its texts."""
    try:
        layout = json.loads((folder / "source.json").read_text(encoding="utf-8"))
        filters = {f["id"]: f["choices"] for f in layout.get("filters", [])}
        texts = {
            path.stem: json.loads(path.read_text(encoding="utf-8"))
            for path in sorted((folder / "texts").glob("*.json"))
        }
        words = [*filters, *(choice for choices in filters.values() for choice in choices)]
        link = layout.get("link", {"name": "", "address": "https://"})
        is_page = isinstance(link["name"], str) and link["address"].startswith("https://")
        english = texts["en"]
        values = [text for some in texts.values() for text in some.values()]
    except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
        yield f"source.json or texts: {error!r}"
        return
    if not all(isinstance(word, str) and WORD.fullmatch(word) for word in words):
        yield "source.json: filters and choices are letters, digits and dashes"
        return
    if not is_page:
        yield "source.json: the address of the link must start with https"
    wanted = {"title", *filters, *(f"{id}-{choice}" for id in filters for choice in filters[id])}
    if english.keys() - {"search"} != wanted:
        yield f"texts/en.json: {sorted((english.keys() - {'search'}) ^ wanted)} are missing or unknown"
    if not all(map(is_text, values)):
        yield "texts: they must be texts"
    if texts.keys() - {"en"} != plugin.get("translations", {}).keys():
        yield "texts: it needs the same languages as the translations of plugin.json"
    for language, some in texts.items():
        if some.keys() != english.keys():
            yield f"texts/{language}.json: {sorted(some.keys() ^ english.keys())} are missing or unknown"


def sound_problems(plugin, folder):
    """What is wrong in the effects applied to the sound, and in their texts."""
    try:
        effects = json.loads((folder / "effects.json").read_text(encoding="utf-8"))["effects"]
        words = [effect["id"] for effect in effects]
        parameters = [(effect["id"], p) for effect in effects for p in effect.get("parameters", [])]
        words += [f"{id}-{parameter['id']}" for id, parameter in parameters]
        ranges = [[p[key] for key in ("min", "default", "max", "step")] for _, p in parameters]
        units = [parameter.get("unit", "") for _, parameter in parameters]
        texts = {
            path.stem: json.loads(path.read_text(encoding="utf-8"))
            for path in sorted((folder / "texts").glob("*.json"))
        }
        names = {language: [some[effect["id"]] for effect in effects] for language, some in texts.items()}
        values = [text for some in texts.values() for text in some.values()]
        offers = {language: some.get("offers") for language, some in plugin.get("translations", {}).items()}
    except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
        yield f"effects.json or texts: {error!r}"
        return
    if not words or len(set(words)) < len(words) or not all(map(WORD.fullmatch, words)):
        yield "effects.json: each effect and parameter needs an id of its own: letters, digits and dashes"
    if any(len(effect.get("parameters", [])) > MOST_PARAMETERS for effect in effects):
        yield f"effects.json: {MOST_PARAMETERS} parameters at most for an effect"
    for low, default, high, step in ranges:
        if not all(type(n) in (int, float) for n in (low, default, high, step)):
            yield "effects.json: min, max, step and default must be numbers"
        elif not (low < high and low <= default <= high and step > 0):
            yield "effects.json: default must be from min to max, and step above 0"
    if not all(isinstance(unit, str) for unit in units) or not all(map(is_text, values)):
        yield "effects.json or texts: units and names must be texts"
    if names != offers | {"en": plugin.get("offers")}:
        yield "offers must be the names of the effects, in the same order and languages"
    for language, some in texts.items():
        if some.keys() != set(words):
            yield f"texts/{language}.json: {sorted(some.keys() ^ set(words))} are missing or unknown"


def jpeg_size(data):
    """Width and height, or None when it is not a JPEG."""
    at = 2
    while data[:2] == b"\xff\xd8" and at + 9 <= len(data) and data[at] == 0xFF:
        mark = data[at + 1]
        # The start of the picture, apart from three other marks in the same range.
        if 0xC0 <= mark <= 0xCF and mark not in (0xC4, 0xC8, 0xCC):
            height, width = struct.unpack(">HH", data[at + 5 : at + 9])
            return width, height
        at += 2 + int.from_bytes(data[at + 2 : at + 4])
    return None


def picture_problems(folder):
    """What is wrong in the pictures of the splash screen."""
    pictures = sorted(folder.glob("*.jpg"))
    if not pictures:
        yield "it has no picture"
    for picture in pictures:
        if jpeg_size(picture.read_bytes()) != SPLASH:
            yield f"{picture.name} must be a JPEG of {SPLASH[0]} x {SPLASH[1]} pixels"


def pack(folder):
    """The same files always give the same package, on every computer: no dates, and no compression."""
    package = io.BytesIO()
    with zipfile.ZipFile(package, "w", zipfile.ZIP_STORED) as archive:
        paths = [path for path in folder.rglob("*") if path.is_file()]
        names = {path.relative_to(folder).as_posix(): path for path in paths}
        # The license of the repository, unless the plugin has its own.
        names.setdefault("LICENSE", folder.parent.parent / "LICENSE")
        for name in sorted(names):
            entry = zipfile.ZipInfo(name)
            entry.create_system = 3
            entry.external_attr = 0o644 << 16
            archive.writestr(entry, names[name].read_bytes())
    return package.getvalue()


def build(root, write):
    """Returns what is wrong. Nothing is written then."""
    errors, plugins, packages = [], [], {}
    folders = sorted(path.parent for path in root.glob("plugins/*/plugin.json"))
    for folder in folders:
        name = folder.relative_to(root).as_posix()
        try:
            plugin = json.loads((folder / "plugin.json").read_text(encoding="utf-8"))
        except ValueError as error:
            errors.append(f"{name}: {error}")
            continue
        found = [f"{name}: {problem}" for problem in problems(plugin, folder.name)]
        if not found and plugin["kind"] == "visualizations":
            found = [f"{name}: {problem}" for problem in effect_problems(plugin, folder)]
        if not found and plugin["kind"] == "sources":
            found = [f"{name}: {problem}" for problem in source_problems(plugin, folder)]
        if not found and plugin["kind"] == "effects":
            found = [f"{name}: {problem}" for problem in sound_problems(plugin, folder)]
        if not found and plugin["kind"] == "pictures":
            found = [f"{name}: {problem}" for problem in picture_problems(folder)]
        if not found and plugin["kind"] in MODULES:
            found = [f"{name}: {problem}" for problem in code_problems(plugin, folder)]
        errors += found
        if found:
            continue
        data = pack(folder)
        file = f"{plugin['id']}-{plugin['version']}.llama"
        packages[file] = data
        plugins.append(plugin | {"size": len(data), "sha256": hashlib.sha256(data).hexdigest()})

    # Players may have this version: the change would not reach them.
    catalog = root / "catalog.json"
    old = json.loads(catalog.read_text(encoding="utf-8"))["plugins"] if catalog.exists() else []
    published = {(plugin["id"], plugin["version"]): plugin["sha256"] for plugin in old}
    for plugin in plugins:
        before = published.get((plugin["id"], plugin["version"]), plugin["sha256"])
        if before != plugin["sha256"]:
            errors.append(f"plugins/{plugin['id']}: it changed, and needs a new version")
    if errors:
        return errors

    folder = root / "packages"
    text = json.dumps({"plugins": plugins}, ensure_ascii=False, indent=2) + "\n"
    present = {path.name: path.read_bytes() for path in folder.glob("*.llama")}
    if catalog.exists() and catalog.read_text(encoding="utf-8") == text and present == packages:
        return []
    if not write:
        return ["the packages or the catalog are not up to date: run ./build.py --write"]
    folder.mkdir(exist_ok=True)
    for name in present.keys() - packages.keys():
        (folder / name).unlink()
    for name, data in packages.items():
        (folder / name).write_bytes(data)
    catalog.write_text(text, encoding="utf-8", newline="\n")
    print("the packages and the catalog are written")
    return []


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--write", action="store_true")
    errors = build(ROOT, parser.parse_args().write)
    for error in errors:
        print(error, file=sys.stderr)
    if errors:
        sys.exit(1)
    print("all is right")


if __name__ == "__main__":
    main()
