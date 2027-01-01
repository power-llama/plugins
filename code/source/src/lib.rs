//! What a plugin of sources gives to the program: the functions that it calls, and what they answer. See
//! `docs/api.md` for what each one does.

use std::collections::BTreeMap;

pub use decoder::{alloc, answer_text, error, take};
use serde::{Deserialize, Serialize};

/// What the user looks for.
#[derive(Debug, Default, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Question {
    pub search: String,
    /// What was chosen, by filter. Those that keep everything are not there.
    pub filters: BTreeMap<String, String>,
    /// The `id` of the folder to list. None: the first one, or there are no folders.
    pub folder: Option<String>,
}

/// Something to play, or a folder.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    /// What `played` gets, or the next question for a folder.
    pub id: String,
    pub name: String,
    pub details: String,
    pub address: String,
    /// It is opened rather than played, and needs no address.
    pub folder: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Request {
    /// They give the same thing: the program asks one, then others if it fails, in any order.
    pub addresses: Vec<String>,
    /// `GET` when it is empty.
    pub method: String,
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

impl Request {
    pub fn get(addresses: Vec<String>) -> Self {
        Self {
            addresses,
            ..Self::default()
        }
    }
}

/// What a server answered.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Answer {
    /// None: no server answered.
    pub status: Option<u16>,
    /// Their names are in lower case.
    pub headers: BTreeMap<String, String>,
    #[serde(skip)]
    pub body: Vec<u8>,
}

impl Answer {
    /// The body, unless the answer is an error.
    pub fn good(&self) -> Option<&[u8]> {
        let is_good = self
            .status
            .is_some_and(|status| (200..300).contains(&status));
        is_good.then_some(&self.body)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reply {
    /// The program does it, and gives the answer to `Source::answer`.
    Request(Request),
    Items(Vec<Item>),
    Error(String),
}

pub trait Source: Default {
    fn ask(&mut self, question: Question) -> Reply;

    /// To the last request. The reply may be another one, such as for the next page of a list.
    fn answer(&mut self, answer: Answer) -> Reply;

    /// Something plays: how to tell it to the server, which may come between a request and its answer. What it
    /// answers is not read.
    fn played(&mut self, _id: &str) -> Request {
        Request::default()
    }
}

/// Reads a question, and writes the reply.
pub fn ask(source: &mut impl Source, question: &[u8]) -> String {
    match serde_json::from_slice(question) {
        Ok(question) => text(&source.ask(question)),
        Err(problem) => error(&problem.to_string()),
    }
}

/// The same for an answer: `head` has all of it but the body.
pub fn answer(source: &mut impl Source, head: &[u8], body: Vec<u8>) -> String {
    match serde_json::from_slice(head) {
        Ok(head) => text(&source.answer(Answer { body, ..head })),
        Err(problem) => error(&problem.to_string()),
    }
}

pub fn text(reply: &Reply) -> String {
    serde_json::to_string(reply).expect("only texts")
}

/// `address?key=value&key=value`
pub fn address(start: &str, query: &[(&str, &str)]) -> String {
    let query = query
        .iter()
        .map(|(key, value)| format!("{key}={}", quoted(value)));
    let query: Vec<_> = query.collect();
    if query.is_empty() {
        return start.to_owned();
    }
    format!("{start}?{}", query.join("&"))
}

fn quoted(text: &str) -> String {
    let mut quoted = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                quoted.push(byte.into());
            }
            _ => quoted += &format!("%{byte:02X}"),
        }
    }
    quoted
}

/// The functions of a plugin with this `Source`.
#[macro_export]
macro_rules! find_in {
    ($source:ty) => {
        #[cfg(target_arch = "wasm32")]
        mod exports {
            use super::*;
            use std::cell::RefCell;

            thread_local! {
                static SOURCE: RefCell<$source> = RefCell::default();
            }

            #[unsafe(no_mangle)]
            extern "C" fn power_alloc(size: usize) -> *mut u8 {
                $crate::alloc(size)
            }

            #[unsafe(no_mangle)]
            unsafe extern "C" fn power_ask(place: *mut u8, size: usize) -> u64 {
                let question = unsafe { $crate::take(place, size) };
                let text = SOURCE.with_borrow_mut(|source| $crate::ask(source, &question));
                $crate::answer_text(&text)
            }

            #[unsafe(no_mangle)]
            unsafe extern "C" fn power_answer(
                head: *mut u8,
                head_size: usize,
                body: *mut u8,
                body_size: usize,
            ) -> u64 {
                let head = unsafe { $crate::take(head, head_size) };
                let body = unsafe { $crate::take(body, body_size) };
                let text = SOURCE.with_borrow_mut(|source| $crate::answer(source, &head, body));
                $crate::answer_text(&text)
            }

            #[unsafe(no_mangle)]
            unsafe extern "C" fn power_played(place: *mut u8, size: usize) -> u64 {
                let id = unsafe { $crate::take(place, size) };
                let id = String::from_utf8_lossy(&id);
                let tell = SOURCE.with_borrow_mut(|source| $crate::Source::played(source, &id));
                $crate::answer_text(&$crate::text(&$crate::Reply::Request(tell)))
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_addresses() {
        assert_eq!(address("https://a/b", &[]), "https://a/b");
        assert_eq!(
            address("https://a/b", &[("name", "é & b"), ("limit", "3")]),
            "https://a/b?name=%C3%A9%20%26%20b&limit=3"
        );
    }

    #[test]
    fn writes_what_the_program_reads() {
        let get = Reply::Request(Request::get(vec!["https://a".to_owned()]));
        let expected =
            r#"{"request":{"addresses":["https://a"],"method":"","headers":{},"body":""}}"#;
        assert_eq!(text(&get), expected);
        let item = Item {
            id: "1".to_owned(),
            name: "\"One\"".to_owned(),
            ..Item::default()
        };
        let expected =
            r#"{"items":[{"id":"1","name":"\"One\"","details":"","address":"","folder":false}]}"#;
        assert_eq!(text(&Reply::Items(vec![item])), expected);
        assert_eq!(text(&Reply::Error("no".to_owned())), r#"{"error":"no"}"#);
    }

    /// Between two marks.
    fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
        let text = &text[text.find(start)? + start.len()..];
        text.find(end).map(|end| &text[..end])
    }

    /// Lists folders as WebDAV does: a method, headers and a body of its own.
    #[derive(Default)]
    struct WebDav;

    impl Source for WebDav {
        fn ask(&mut self, question: Question) -> Reply {
            let folder = question.folder.unwrap_or("/music/".to_owned());
            Reply::Request(Request {
                addresses: vec![format!("https://dav.example{folder}")],
                method: "PROPFIND".to_owned(),
                headers: [("Depth".to_owned(), "1".to_owned())].into(),
                body: "<propfind xmlns='DAV:'><prop><resourcetype/></prop></propfind>".to_owned(),
            })
        }

        fn answer(&mut self, answer: Answer) -> Reply {
            assert_eq!(answer.status, Some(207));
            let list = String::from_utf8(answer.body).unwrap();
            let items = list.split("<response>").skip(1).map(|one| {
                let path = between(one, "<href>", "</href>").unwrap();
                Item {
                    id: path.to_owned(),
                    name: path
                        .trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .unwrap()
                        .to_owned(),
                    address: format!("https://dav.example{path}"),
                    folder: one.contains("<collection/>"),
                    ..Item::default()
                }
            });
            Reply::Items(items.collect())
        }
    }

    #[test]
    fn webdav_would_fit() {
        let asked = ask(
            &mut WebDav,
            br#"{"search":"","filters":{},"folder":"/music/a/"}"#,
        );
        assert!(
            asked.contains(r#""method":"PROPFIND","headers":{"Depth":"1"}"#),
            "{asked}"
        );
        assert!(asked.contains("https://dav.example/music/a/"), "{asked}");
        let list = "<multistatus><response><href>/music/a/b/</href><collection/></response>\
                    <response><href>/music/a/one.mp3</href></response></multistatus>";
        let found = answer(&mut WebDav, br#"{"status":207,"headers":{}}"#, list.into());
        assert!(found.contains(
            r#""name":"b","details":"","address":"https://dav.example/music/a/b/","folder":true"#
        ));
        assert!(
            found.contains(r#""address":"https://dav.example/music/a/one.mp3","folder":false"#)
        );
    }

    /// Lists a bucket as S3 does: prefixes for folders, and pages.
    #[derive(Default)]
    struct S3 {
        prefix: String,
        items: Vec<Item>,
    }

    impl S3 {
        fn page(&self, next: Option<&str>) -> Reply {
            let mut query = vec![
                ("list-type", "2"),
                ("delimiter", "/"),
                ("prefix", &self.prefix),
            ];
            query.extend(next.map(|next| ("continuation-token", next)));
            Reply::Request(Request::get(vec![address(
                "https://s3.example/bucket",
                &query,
            )]))
        }
    }

    impl Source for S3 {
        fn ask(&mut self, question: Question) -> Reply {
            self.prefix = question.folder.unwrap_or_default();
            self.items.clear();
            self.page(None)
        }

        fn answer(&mut self, answer: Answer) -> Reply {
            let list = String::from_utf8(answer.good().unwrap().to_vec()).unwrap();
            for (mark, end, folder) in [("<Prefix>", "</Prefix>", true), ("<Key>", "</Key>", false)]
            {
                let names = list
                    .split(mark)
                    .skip(1)
                    .filter_map(|rest| rest.split(end).next());
                self.items.extend(names.map(|name| Item {
                    id: name.to_owned(),
                    name: name.strip_prefix(&self.prefix).unwrap_or(name).to_owned(),
                    address: format!("https://s3.example/bucket/{name}"),
                    folder,
                    ..Item::default()
                }));
            }
            match between(&list, "<NextContinuationToken>", "<") {
                Some(next) => self.page(Some(next)),
                None => Reply::Items(std::mem::take(&mut self.items)),
            }
        }
    }

    #[test]
    fn s3_would_fit() {
        let mut s3 = S3::default();
        let asked = ask(&mut s3, br#"{"folder":"a/"}"#);
        let start = "https://s3.example/bucket?list-type=2&delimiter=%2F&prefix=a%2F";
        assert!(asked.contains(&format!("\"{start}\"")), "{asked}");
        let head = br#"{"status":200}"#;
        let first = "<Prefix>a/b/</Prefix><NextContinuationToken>x=</NextContinuationToken>";
        let asked = answer(&mut s3, head, first.into());
        assert!(
            asked.contains(&format!("{start}&continuation-token=x%3D")),
            "{asked}"
        );
        let found = answer(&mut s3, head, "<Key>a/one.mp3</Key>".into());
        assert!(
            found.contains(r#""name":"b/""#) && found.contains(r#""name":"one.mp3""#),
            "{found}"
        );
    }
}
