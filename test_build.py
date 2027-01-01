import json
import struct
import tempfile
import unittest
import zipfile
from pathlib import Path

from build import build

PLUGIN = {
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
            "signatures": [{"at": 0, "bytes": "494d504d"}],
        }
    ],
}


class Build(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        (self.root / "LICENSE").write_text("free")
        self.folder = self.root / "plugins" / "modules"
        self.folder.mkdir(parents=True)
        (self.folder / "decoder.wasm").write_bytes(b"\0asm")
        self.describe()

    def describe(self, **changes):
        text = json.dumps(PLUGIN | changes)
        (self.folder / "plugin.json").write_text(text)

    def catalog(self):
        return json.loads((self.root / "catalog.json").read_text())["plugins"]

    def test_writes_packages_and_catalog(self):
        self.assertEqual(len(build(self.root, False)), 1)
        self.assertEqual(build(self.root, True), [])
        self.assertEqual(build(self.root, False), [])
        [entry] = self.catalog()
        path = self.root / "packages" / "modules-1.0.0.llama"
        self.assertEqual(entry["size"], path.stat().st_size)
        self.assertEqual(entry["formats"], PLUGIN["formats"])
        with zipfile.ZipFile(path) as archive:
            self.assertEqual(archive.namelist(), ["LICENSE", "decoder.wasm", "plugin.json"])

    def test_a_change_needs_a_version(self):
        build(self.root, True)
        (self.folder / "more.bin").write_bytes(b"llama")
        self.assertIn("needs a new version", build(self.root, True)[0])
        self.describe(version="1.0.1")
        self.assertEqual(build(self.root, True), [])
        packages = [path.name for path in (self.root / "packages").iterdir()]
        self.assertEqual(packages, ["modules-1.0.1.llama"])

    def test_takes_translations(self):
        texts = {"name": "Modules", "description": "Musique de trackers"}
        self.describe(translations={"fr": texts, "zh-Hans": texts})
        self.assertEqual(build(self.root, True), [])

    def test_refuses_bad_descriptions(self):
        signature = [{"name": "It", "extensions": ["it"], "signatures": [{"at": 2047, "bytes": "0000"}]}]
        for changes in [
            {"id": "other"},
            {"kind": "smells"},
            {"version": "1.0"},
            {"interface": 99},
            {"interface": 1},
            {"formats": [{"name": "It", "extensions": ["it"], "types": ["audio"]}]},
            {"license": ""},
            {"formats": []},
            {"formats": [{"name": "It", "extensions": [".IT"]}]},
            {"formats": signature},
            {"kind": "effects"},
            {"servers": ["example.com"]},
            {"surprise": 1},
            {"translations": {"French": {"name": "Modules", "description": "Musique"}}},
            {"translations": {"fr": {"name": "Modules"}}},
            {"translations": {"fr": {"name": "Modules", "description": "Musique", "offers": ["Un"]}}},
        ]:
            self.describe(**changes)
            with self.subTest(changes):
                self.assertNotEqual(build(self.root, True), [])
        self.assertFalse((self.root / "catalog.json").exists())

    def test_checks_effects(self):
        effect = {"id": "sun", "name": "Sun", "names": {"fr": "Soleil"}, "shader": "sun.glsl"}
        self.describe(kind="visualizations", formats=[], offers=["Sun"])
        (self.folder / "sun.glsl").write_text("")
        for effects, right in [
            (None, False),
            ([effect], True),
            ([effect, effect], False),
            ([effect | {"name": "Moon"}], False),
            ([effect | {"shader": "moon.glsl"}], False),
            ([effect | {"pictures": {"llama": "missing.png"}}], False),
            ([effect | {"pictures": {"Not a name": "sun.glsl"}}], False),
            ([effect | {"id": "../sun"}], False),
        ]:
            if effects:
                (self.folder / "effects.json").write_text(json.dumps({"effects": effects}))
            with self.subTest(effects):
                (self.root / "catalog.json").unlink(missing_ok=True)
                self.assertEqual(build(self.root, True) == [], right)

    def test_checks_effects(self):
        right = {"kind": "effects", "interface": 4, "formats": [], "offers": ["Echo"]}
        self.describe(**right)
        parameter = {"id": "size", "min": 0, "max": 10, "step": 1, "default": 5}
        (self.folder / "texts").mkdir()
        (self.folder / "effects.wasm").write_bytes(b"\0asm")

        def write(changes={}, name="Echo"):
            effects = {"effects": [{"id": "echo", "parameters": [parameter | changes]}]}
            (self.folder / "effects.json").write_text(json.dumps(effects))
            texts = {"echo": name, "echo-size": "Size"}
            (self.folder / "texts" / "en.json").write_text(json.dumps(texts))

        write()
        self.assertEqual(build(self.root, True), [])
        for changes in [{"default": 11}, {"step": 0}, {"min": "a"}, {"id": "a b"}, {"id": "other"}]:
            write(changes)
            self.assertNotEqual(build(self.root, True), [], changes)
        write(name="Other")
        self.assertNotEqual(build(self.root, True), [])

    def test_checks_pictures(self):
        self.describe(kind="pictures", interface=6, formats=[])
        (self.folder / "pictures.wasm").write_bytes(b"\0asm")
        self.assertNotEqual(build(self.root, True), [])

        def write(width, height):
            comment = b"\xff\xfe\x00\x04hi"
            frame = b"\xff\xc0\x00\x11\x08" + struct.pack(">HH", height, width) + bytes(12)
            (self.folder / "1.jpg").write_bytes(b"\xff\xd8" + comment + frame)

        write(1280, 720)
        self.assertEqual(build(self.root, True), [])
        write(1672, 941)
        self.assertIn("1.jpg must be", build(self.root, True)[0])
        (self.folder / "1.jpg").write_bytes(b"llama")
        self.assertIn("1.jpg must be", build(self.root, True)[0])

    def test_checks_sources(self):
        right = {"kind": "sources", "interface": 3, "formats": [], "servers": ["*.example.com"]}
        french = {"fr": {"name": "Musique", "description": "Des sons"}}
        layout = {"filters": [{"id": "genre", "choices": ["pop"]}]}
        texts = {"title": "Music", "genre": "All genres", "genre-pop": "Pop"}
        (self.folder / "source.wasm").write_bytes(b"\0asm")
        (self.folder / "texts").mkdir()
        for changes, window, english, translated, is_right in [
            ({}, layout, texts, None, True),
            ({}, layout, texts | {"search": "Name:"}, None, True),
            ({"translations": french}, layout, texts, texts, True),
            ({"translations": french}, layout, texts, None, False),
            ({"translations": french}, layout, texts, {"title": "Musique"}, False),
            ({}, layout, {"title": "Music"}, None, False),
            ({}, layout, texts | {"more": "More"}, None, False),
            ({}, {"link": {"name": "Page", "address": "http://a"}}, {"title": "Music"}, None, False),
            ({}, {"filters": [{"id": "../genre", "choices": []}]}, texts, None, False),
            ({"interface": 2}, layout, texts, None, False),
            ({"servers": []}, layout, texts, None, False),
            ({"servers": ["*.com"]}, layout, texts, None, False),
            ({"servers": ["https://example.com"]}, layout, texts, None, False),
        ]:
            self.describe(**right | changes)
            (self.folder / "source.json").write_text(json.dumps(window))
            (self.folder / "texts" / "en.json").write_text(json.dumps(english))
            (self.folder / "texts" / "fr.json").unlink(missing_ok=True)
            if translated:
                (self.folder / "texts" / "fr.json").write_text(json.dumps(translated))
            with self.subTest(changes=changes, window=window, english=english):
                (self.root / "catalog.json").unlink(missing_ok=True)
                self.assertEqual(build(self.root, True) == [], is_right)


if __name__ == "__main__":
    unittest.main()
