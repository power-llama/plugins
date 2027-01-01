//! WebAssembly fails where other systems let mistakes pass, such as in the memory.

use std::path::Path;

use wasmtime::{Engine, Instance, Module, Store, WasmParams};

struct Plugin {
    store: Store<()>,
    instance: Instance,
}

impl Plugin {
    fn start(id: &str) -> Self {
        let plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
        let engine = Engine::default();
        let files = [
            "decoder.wasm",
            "source.wasm",
            "effects.wasm",
            "pictures.wasm",
        ]
        .map(|file| plugins.join(id).join(file));
        let file = files.iter().find(|file| file.exists()).unwrap();
        let module = Module::from_file(&engine, file).unwrap();
        let mut store = Store::new(&engine, ());
        let instance = Instance::new(&mut store, &module, &[]).unwrap();
        Self { store, instance }
    }

    fn give(&mut self, data: &[u8]) -> (u32, u32) {
        let size = data.len() as u32;
        let alloc = self.instance.get_typed_func(&mut self.store, "power_alloc");
        let place: u32 = alloc.unwrap().call(&mut self.store, size).unwrap();
        let memory = self.instance.get_memory(&mut self.store, "memory").unwrap();
        memory.write(&mut self.store, place as usize, data).unwrap();
        (place, size)
    }

    fn call<P: WasmParams>(&mut self, function: &str, parameters: P) -> Vec<u8> {
        let answer = self.number(function, parameters);
        let (place, size) = ((answer >> 32) as usize, answer as u32 as usize);
        let memory = self.instance.get_memory(&mut self.store, "memory").unwrap();
        memory.data(&self.store)[place..place + size].to_vec()
    }

    fn number<P: WasmParams>(&mut self, function: &str, parameters: P) -> u64 {
        let function = self.instance.get_typed_func(&mut self.store, function);
        function.unwrap().call(&mut self.store, parameters).unwrap()
    }

    fn open(&mut self, function: &str, data: &[u8]) -> String {
        let place = self.give(data);
        String::from_utf8(self.call(function, place)).unwrap()
    }
}

fn fixture(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures");
    std::fs::read(folder.join(name)).unwrap()
}

fn peak(sound: &[u8]) -> f32 {
    let (samples, _) = sound.as_chunks();
    let samples = samples.iter().map(|bytes| f32::from_le_bytes(*bytes));
    samples.fold(0.0, |max, sample| max.max(sample.abs()))
}

/// Plays all of it, then again from ten seconds.
fn play(plugin: &mut Plugin, frames: u64) {
    for start in [0, 480_000] {
        while plugin.number("power_seek", start) < start {}
        let (mut time, mut loudest) = (start, 0.0_f32);
        while time < frames {
            let sound = plugin.call("power_render", ());
            assert!(!sound.is_empty(), "it ends at {time}, not {frames}");
            time += sound.len() as u64 / 8;
            loudest = loudest.max(peak(&sound));
        }
        assert!((0.02..1.0).contains(&loudest), "{loudest}");
    }
}

#[test]
fn plays_modules() {
    for name in ["steps.mod", "steps.s3m", "steps.xm", "steps.it"] {
        let mut plugin = Plugin::start("modules");
        let about = plugin.open("power_open", &fixture(name));
        assert!(
            about.contains(r#""frames":788160,"title":"Llama steps""#),
            "{about}"
        );
        play(&mut plugin, 788_160);
        let error = plugin.open("power_open", b"llama");
        assert!(error.starts_with(r#"{"error":"#), "{error}");
    }
}

#[test]
fn plays_midi() {
    let mut plugin = Plugin::start("midi");
    let about = plugin.open("power_open", &fixture("steps.mid"));
    assert!(about.contains(r#""frames":1053000"#) && about.contains(r#""needs_bank":true"#));
    assert_eq!(plugin.open("power_bank", &fixture("steps.sf2")), "{}");
    play(&mut plugin, 1_053_000);
}

#[test]
fn plays_the_songs_of_a_file() {
    let mut plugin = Plugin::start("sid");
    let about = plugin.open("power_open", &fixture("steps.sid"));
    assert!(
        about.contains(r#""frames":null,"title":"Llama steps""#),
        "{about}"
    );
    for (asked, number) in [(0, 2), (3, 3), (1, 1)] {
        let song = String::from_utf8(plugin.call("power_song", asked)).unwrap();
        let start = format!(r#"{{"number":{number},"count":3,"artist":"Llamelody""#);
        assert!(song.starts_with(&start), "{song}");
    }
    let error = String::from_utf8(plugin.call("power_song", 4)).unwrap();
    assert!(error.starts_with(r#"{"error":"#), "{error}");
    let mut sound = Vec::new();
    while sound.len() < 4 * 480_000 {
        sound.append(&mut plugin.call("power_render", ()));
    }
    assert!((0.05..1.0).contains(&peak(&sound)));
    // Three minutes further.
    while plugin.number("power_seek", 9_120_000_u64) < 9_120_000 {}
    assert!(peak(&plugin.call("power_render", ())) > 0.02);
}

#[test]
fn plays_speex() {
    let file = fixture("sine.spx");
    // The first page has the first packet, and the last one the sound.
    let mut plugin = Plugin::start("speex");
    let about = plugin.open("power_packets", &file[28..28 + usize::from(file[27])]);
    assert!(about.contains(r#""channels":2"#), "{about}");
    let page = file.windows(4).rposition(|bytes| bytes == b"OggS").unwrap();
    let count = usize::from(file[page + 26]);
    let mut at = page + 27 + count;
    let mut loudest = 0.0_f32;
    for &length in &file[page + 27..page + 27 + count] {
        let place = plugin.give(&file[at..at + usize::from(length)]);
        loudest = loudest.max(peak(&plugin.call("power_decode", place)));
        at += usize::from(length);
    }
    assert!((0.05..0.3).contains(&loudest), "{loudest}");
}

#[test]
fn finds_radios() {
    let mut plugin = Plugin::start("radios");
    let mut asks = |body: Option<&str>| {
        let reply = match body {
            None => {
                let question = br#"{"search":"a b","filters":{"genre":"rap"},"folder":null}"#;
                let place = plugin.give(question);
                plugin.call("power_ask", place)
            }
            Some(body) => {
                let (head, head_size) = plugin.give(br#"{"status":200,"headers":{}}"#);
                let (body, body_size) = plugin.give(body.as_bytes());
                plugin.call("power_answer", (head, head_size, body, body_size))
            }
        };
        String::from_utf8(reply).unwrap()
    };
    let servers = asks(None);
    assert!(
        servers.contains("https://all.api.radio-browser.info/json/servers"),
        "{servers}"
    );
    let search = asks(Some(r#"[{"name":"de1.api.radio-browser.info"}]"#));
    assert!(search.contains("https://de1.api.radio-browser.info/json/stations/search?name=a%20b&"));
    assert!(search.contains("&tag=rap"), "{search}");
    let station = r#"[{"stationuuid":"a-1","name":"One","url":"http://a/one","codec":"MP3"}]"#;
    let found = asks(Some(station));
    let expected = r#"{"items":[{"id":"a-1","name":"One","details":"MP3","address":"http://a/one","folder":false}]}"#;
    assert_eq!(found, expected);
    let played = plugin.open("power_played", b"a-1");
    assert!(
        played.contains("https://de1.api.radio-browser.info/json/url/a-1"),
        "{played}"
    );
}

#[test]
fn changes_the_sound() {
    for effect in 0..2_u32 {
        let mut plugin = Plugin::start("sound-effects");
        let start = plugin
            .instance
            .get_typed_func(&mut plugin.store, "power_start");
        let place: u32 = start
            .unwrap()
            .call(&mut plugin.store, (effect, 48000_u32, 2_u32))
            .unwrap();
        assert!(place > 0);
        let set = plugin
            .instance
            .get_typed_func::<(u32, f32), ()>(&mut plugin.store, "power_set");
        let set = set.unwrap();
        for (number, value) in [
            (0, if effect == 0 { 50.0 } else { -20.0 }),
            (1, 10.0),
            (2, 0.0),
        ] {
            set.call(&mut plugin.store, (number, value)).unwrap();
        }
        if effect == 0 {
            set.call(&mut plugin.store, (2, 100.0)).unwrap();
        }
        let process = plugin
            .instance
            .get_typed_func::<u32, ()>(&mut plugin.store, "power_process");
        let process = process.unwrap();
        let memory = plugin
            .instance
            .get_memory(&mut plugin.store, "memory")
            .unwrap();
        let loud: Vec<u8> = [0.5_f32; 512]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        for _ in 0..200 {
            memory
                .write(&mut plugin.store, place as usize, &loud)
                .unwrap();
            process.call(&mut plugin.store, 256).unwrap();
        }
        let mut changed = vec![0; loud.len()];
        memory
            .read(&plugin.store, place as usize, &mut changed)
            .unwrap();
        let peak = peak(&changed);
        assert!(
            peak > 0.01 && peak <= 1.0 && changed != loud,
            "{effect}: {peak}"
        );
    }
}

#[test]
fn chooses_llamas() {
    let mut plugin = Plugin::start("llamas");
    for (date, zone, chance, picture) in [
        ("2026-12-18", "Europe/Paris", 0, "\"christmas.jpg\""),
        ("2026-12-31", "Europe/Paris", 1, "\"christmas.jpg\""),
        ("2027-01-01", "Europe/Paris", 1, "\"1.jpg\""),
        ("2027-01-01", "Europe/Paris", 0, "null"),
    ] {
        let question = format!(
            r#"{{"date":"{date}","time":"12:00:00","language":"fr","locale":"fr-FR","zone":"{zone}","chance":{chance}}}"#
        );
        let answer = plugin.open("power_picture", question.as_bytes());
        assert_eq!(answer, format!(r#"{{"picture":{picture}}}"#));
    }
}
