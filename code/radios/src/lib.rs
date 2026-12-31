//! Finds radios in a directory on the Internet, [Radio Browser](https://api.radio-browser.info/).

use std::collections::HashSet;

use serde_json::Value;
use source::{Answer, Item, Question, Reply, Request, Source, address};

/// Leads to any of the servers, of which it gives the list.
const ANY_SERVER: &str = "https://all.api.radio-browser.info";
const DOMAIN: &str = ".api.radio-browser.info";
/// Radios to ask for.
const MOST: &str = "300";
/// What the program decodes, as the directory calls it.
const CODECS: [&str; 4] = ["MP3", "AAC", "AAC+", "OGG"];

/// What the directory calls the genres that have another name there: a radio has any words that its listeners
/// gave it. More precise ones that contain them are found too, such as `classic rock`.
const TAGS: [(&str, &str); 5] = [
    ("hiphop", "hip hop"),
    ("seventies", "1970s"),
    ("eighties", "1980s"),
    ("nineties", "1990s"),
    ("noughties", "2000s"),
];

#[derive(Default)]
pub struct Radios {
    /// Once they are known.
    servers: Vec<String>,
    /// What waits for the servers.
    question: Option<Question>,
}

source::find_in!(Radios);

impl Radios {
    fn search(&self, question: &Question) -> Reply {
        let filter = |name: &str| question.filters.get(name).map(String::as_str);
        let mut query = vec![
            ("name", question.search.trim()),
            ("order", "clickcount"),
            ("reverse", "true"),
            ("hidebroken", "true"),
            ("limit", MOST),
        ];
        if let Some(genre) = filter("genre") {
            let mut tags = TAGS.iter();
            let tag = tags.find_map(|(name, tag)| (*name == genre).then_some(*tag));
            query.push(("tag", tag.unwrap_or(genre)));
        }
        query.extend(filter("country").map(|country| ("countrycode", country)));
        Reply::Request(self.everywhere("/json/stations/search", &query))
    }

    fn everywhere(&self, path: &str, query: &[(&str, &str)]) -> Request {
        let servers = self.servers.iter();
        let addresses = servers.map(|server| address(&format!("{server}{path}"), query));
        Request::get(addresses.collect())
    }
}

impl Source for Radios {
    /// By name, those that are listened to the most first. Without a name, it finds these among all.
    fn ask(&mut self, question: Question) -> Reply {
        if !self.servers.is_empty() {
            self.question = None;
            return self.search(&question);
        }
        self.question = Some(question);
        Reply::Request(Request::get(vec![format!("{ANY_SERVER}/json/servers")]))
    }

    fn answer(&mut self, answer: Answer) -> Reply {
        let list = answer
            .good()
            .and_then(|body| serde_json::from_slice::<Value>(body).ok());
        if let Some(question) = self.question.take() {
            self.servers = list.as_ref().map(read_servers).unwrap_or_default();
            self.servers.push(ANY_SERVER.to_owned());
            return self.search(&question);
        }
        let Some(radios) = list.as_ref().and_then(read) else {
            // Others may be there the next time.
            self.servers.clear();
            return Reply::Error("no server answers".to_owned());
        };
        Reply::Items(radios)
    }

    /// As the directory wants: this makes its order.
    fn played(&mut self, id: &str) -> Request {
        self.everywhere(&format!("/json/url/{id}"), &[])
    }
}

fn read_servers(list: &Value) -> Vec<String> {
    let names = list.as_array().into_iter().flatten();
    let names = names.filter_map(|server| server["name"].as_str());
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let names = names.filter(|name| {
        name.strip_suffix(DOMAIN)
            .is_some_and(|first| !first.is_empty() && first.chars().all(is_name))
    });
    // They come once for each of their IP addresses.
    let mut seen = HashSet::new();
    let names = names.filter(|name| seen.insert(*name));
    names.map(|name| format!("https://{name}")).collect()
}

/// `None` when this is not a list.
fn read(list: &Value) -> Option<Vec<Item>> {
    let mut seen = HashSet::new();
    let radios = list.as_array()?.iter().filter_map(radio);
    // Some are there several times.
    Some(
        radios
            .filter(|radio| seen.insert(radio.address.clone()))
            .collect(),
    )
}

/// `None` for those that cannot be played.
fn radio(value: &Value) -> Option<Item> {
    let text = |key: &str| {
        let words = value[key].as_str().unwrap_or_default();
        let words = words.split(|c: char| c.is_whitespace() || c.is_control());
        let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
        words.join(" ")
    };
    let codec = text("codec").to_uppercase();
    if value["hls"].as_u64() == Some(1) || !CODECS.contains(&codec.as_str()) {
        return None;
    }
    // `FR  MP3  128 kbps`
    let kbps = value["bitrate"].as_u64().filter(|kbps| *kbps > 0);
    let kbps = kbps.map(|kbps| format!("{kbps} kbps"));
    let details = [text("countrycode"), codec].into_iter().chain(kbps);
    let details: Vec<_> = details.filter(|part| !part.is_empty()).collect();
    // The first one is where the other led when the directory checked it.
    let addresses = ["url_resolved", "url"].map(text);
    let is_address = |text: &String| text.starts_with("http://") || text.starts_with("https://");
    let radio = Item {
        id: text("stationuuid"),
        name: text("name"),
        details: details.join("  "),
        address: addresses.into_iter().find(is_address)?,
        folder: false,
    };
    // It becomes a part of an address.
    let is_id = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let is_right = !radio.name.is_empty() && !radio.id.is_empty() && radio.id.chars().all(is_id);
    is_right.then_some(radio)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn station(name: &str, address: &str) -> Value {
        json!({
            "stationuuid": "d28420a4-eccf", "name": name, "url": "http://a/list.m3u",
            "url_resolved": address, "countrycode": "FR", "codec": "MP3", "bitrate": 128, "hls": 0,
        })
    }

    fn with(key: &str, value: Value) -> Value {
        let mut station = station("Radio", "http://a/b");
        station[key] = value;
        station
    }

    #[test]
    fn reads_radios() {
        let list = json!([
            station(" One\n radio\t", "http://a/one"),
            station("The same", "http://a/one"),
            station("Two", ""),
        ]);
        let radios = read(&list).unwrap();
        let names: Vec<_> = radios.iter().map(|radio| radio.name.as_str()).collect();
        assert_eq!(names, ["One radio", "Two"]);
        assert_eq!(radios[1].address, "http://a/list.m3u");
        assert_eq!(radios[0].details, "FR  MP3  128 kbps");
        assert_eq!(read(&json!({"error": "no"})), None);
    }

    #[test]
    fn leaves_out_what_does_not_play() {
        assert!(radio(&with("codec", json!("aac+"))).is_some());
        for (key, value) in [
            ("hls", json!(1)),
            ("codec", json!("AAC,H.264")),
            ("codec", Value::Null),
            ("name", json!(" ")),
            ("stationuuid", json!("../a")),
        ] {
            assert_eq!(radio(&with(key, value.clone())), None, "{key} {value}");
        }
    }

    #[test]
    fn unknown_details_are_not_shown() {
        let mut station = with("bitrate", json!(0));
        station["countrycode"] = Value::Null;
        assert_eq!(radio(&station).unwrap().details, "MP3");
    }

    #[test]
    fn only_trusts_the_servers_of_the_directory() {
        let list = json!([
            {"name": "de1.api.radio-browser.info"}, {"name": "de1.api.radio-browser.info"},
            {"name": "example.com"}, {"name": "a/b.api.radio-browser.info"}, {},
        ]);
        assert_eq!(read_servers(&list), ["https://de1.api.radio-browser.info"]);
    }

    #[test]
    fn asks_for_the_servers_once() {
        let get = |addresses| Reply::Request(Request::get(addresses));
        let good = |value: &Value| Answer {
            status: Some(200),
            body: value.to_string().into_bytes(),
            ..Answer::default()
        };
        let mut radios = Radios::default();
        assert!(radios.played("a").addresses.is_empty());
        let question = |search: &str| Question {
            search: search.to_owned(),
            folder: None,
            filters: [("genre", "hiphop"), ("country", "FR")]
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .into(),
        };
        let servers = format!("{ANY_SERVER}/json/servers");
        assert_eq!(radios.ask(question("a")), get(vec![servers.clone()]));
        // The user typed more meanwhile.
        assert_eq!(radios.ask(question(" b ")), get(vec![servers.clone()]));
        let list = json!([{"name": "de1.api.radio-browser.info"}]);
        let search = |name: &str| {
            let path = format!(
                "/json/stations/search?name={name}&order=clickcount&reverse=true&hidebroken=true\
                 &limit=300&tag=hip%20hop&countrycode=FR"
            );
            let servers = ["https://de1.api.radio-browser.info", ANY_SERVER];
            get(servers.map(|server| format!("{server}{path}")).into())
        };
        assert_eq!(radios.answer(good(&list)), search("b"));
        let found = good(&json!([station("One", "http://a/one")]));
        assert!(matches!(radios.answer(found), Reply::Items(items) if items.len() == 1));
        assert_eq!(radios.ask(question("c")), search("c"));
        assert_eq!(
            radios.played("d2-e").addresses[0],
            "https://de1.api.radio-browser.info/json/url/d2-e"
        );
        // Without an answer, it looks for servers again.
        assert!(matches!(radios.answer(Answer::default()), Reply::Error(_)));
        assert_eq!(radios.ask(question("c")), get(vec![servers]));
        assert!(
            matches!(radios.answer(Answer::default()), Reply::Request(all) if all.addresses.len() == 1)
        );
    }
}
