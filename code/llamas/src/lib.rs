//! Chooses the llama of the splash screen: one at random, or that of the event of the day.
//!
//! An ordinary llama is `1.jpg`, `2.jpg`... in `plugins/llamas`: count it in `ORDINARY`. A special one has a name, and a
//! line in `EVENTS`: it is only shown then.

mod place;

use place::{Hemisphere, hemisphere, is_in};
use serde::Deserialize;

/// How many there are. That of the program comes besides, as the number 0.
const ORDINARY: u32 = 1;

/// A month and a day.
type Day = (u8, u8);

struct Event {
    /// Name of the picture, without `.jpg`.
    picture: &'static str,
    /// Both included. The first one may be later in the year than the last one.
    days: (Day, Day),
    /// `None`: both.
    hemisphere: Option<Hemisphere>,
    /// Languages with their country, such as `ja-JP`: `en-US` is not `en-GB`. Empty: everywhere.
    locales: &'static [&'static str],
}

const EVENTS: &[Event] = &[Event {
    picture: "christmas",
    days: ((12, 18), (12, 31)),
    // It has snow: for the north only, once the south has its own.
    hemisphere: None,
    locales: &[],
}];

/// What the program says. It also gives the time and the language of the interface.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Moment {
    /// `2026-12-24`
    date: String,
    locale: Option<String>,
    zone: Option<String>,
    /// Another one each time.
    chance: u32,
}

impl Moment {
    fn day(&self) -> Option<Day> {
        let mut parts = self.date.split('-').skip(1);
        let mut next = || parts.next()?.parse().ok();
        Some((next()?, next()?))
    }
}

impl Event {
    fn is_now(&self, moment: &Moment) -> bool {
        let (first, last) = self.days;
        let is_day = moment.day().is_some_and(|day| {
            if first <= last {
                (first..=last).contains(&day)
            } else {
                day >= first || day <= last
            }
        });
        let locale = moment.locale.as_deref();
        let here = || hemisphere(moment.zone.as_deref(), locale);
        is_day
            && self.hemisphere.is_none_or(|wanted| wanted == here())
            && (self.locales.is_empty() || locale.is_some_and(|locale| is_in(locale, self.locales)))
    }
}

/// `None`: the llama of the program.
fn choose(moment: &Moment, events: &[Event], ordinary: u32) -> Option<String> {
    let now: Vec<_> = events.iter().filter(|event| event.is_now(moment)).collect();
    if !now.is_empty() {
        return Some(format!(
            "{}.jpg",
            now[moment.chance as usize % now.len()].picture
        ));
    }
    let number = moment.chance % (ordinary + 1);
    (number > 0).then(|| format!("{number}.jpg"))
}

/// Reads what the program says, and answers it.
pub fn answer(question: &[u8]) -> String {
    match serde_json::from_slice(question) {
        Ok(moment) => {
            let picture = choose(&moment, EVENTS, ORDINARY);
            serde_json::json!({ "picture": picture }).to_string()
        }
        Err(problem) => decoder::error(&problem.to_string()),
    }
}

#[cfg(target_arch = "wasm32")]
mod exports {
    #[unsafe(no_mangle)]
    extern "C" fn power_alloc(size: usize) -> *mut u8 {
        decoder::alloc(size)
    }

    #[unsafe(no_mangle)]
    unsafe extern "C" fn power_picture(place: *mut u8, size: usize) -> u64 {
        let question = unsafe { decoder::take(place, size) };
        decoder::answer_text(&super::answer(&question))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn moment(date: &str, locale: &str, zone: &str, chance: u32) -> Moment {
        Moment {
            date: date.to_owned(),
            locale: Some(locale.to_owned()),
            zone: Some(zone.to_owned()),
            chance,
        }
    }

    fn shown(moment: &Moment) -> Option<String> {
        choose(moment, EVENTS, ORDINARY)
    }

    #[test]
    fn christmas_has_its_days() {
        for day in 18..=31 {
            for chance in 0..10 {
                let now = moment(&format!("2026-12-{day}"), "fr-FR", "Europe/Paris", chance);
                assert_eq!(shown(&now).as_deref(), Some("christmas.jpg"));
            }
        }
        for date in ["2026-12-17", "2027-01-01", "2026-06-20", "", "llama"] {
            for chance in 0..10 {
                let now = shown(&moment(date, "fr-FR", "Europe/Paris", chance));
                assert_ne!(now.as_deref(), Some("christmas.jpg"), "{date}");
            }
        }
    }

    #[test]
    fn christmas_is_everywhere() {
        for (locale, zone) in [("en-AU", "Australia/Sydney"), ("ja-JP", "Asia/Tokyo")] {
            let now = shown(&moment("2026-12-25", locale, zone, 1));
            assert_eq!(now.as_deref(), Some("christmas.jpg"));
        }
    }

    #[test]
    fn events_may_be_of_a_hemisphere() {
        let event = |picture, hemisphere| Event {
            picture,
            days: ((12, 18), (12, 31)),
            hemisphere: Some(hemisphere),
            locales: &[],
        };
        let events = [
            event("snow", Hemisphere::North),
            event("palms", Hemisphere::South),
        ];
        for (zone, picture) in [
            ("Europe/Paris", "snow.jpg"),
            ("Australia/Sydney", "palms.jpg"),
        ] {
            for chance in 0..10 {
                let now = moment("2026-12-25", "en-AU", zone, chance);
                let now = choose(&now, &events, ORDINARY);
                assert_eq!(now.as_deref(), Some(picture));
            }
        }
    }

    #[test]
    fn all_the_ordinary_ones_are_drawn() {
        let drawn = (0..100).map(|chance| {
            let now = moment("2026-06-20", "fr-FR", "Europe/Paris", chance);
            choose(&now, EVENTS, 3)
        });
        let drawn: BTreeSet<_> = drawn.collect();
        let all = [None, Some("1.jpg"), Some("2.jpg"), Some("3.jpg")];
        assert_eq!(drawn, all.map(|name| name.map(str::to_owned)).into());
    }

    #[test]
    fn events_may_be_of_some_places_only() {
        let events = [
            Event {
                picture: "kodomo-no-hi",
                days: ((5, 5), (5, 5)),
                hemisphere: None,
                locales: &["ja-JP"],
            },
            Event {
                picture: "winter",
                days: ((12, 30), (1, 2)),
                hemisphere: None,
                locales: &["en-US"],
            },
        ];
        let shown = |date, locale| {
            let now = moment(date, locale, "Etc/UTC", 0);
            choose(&now, &events, ORDINARY)
        };
        assert_eq!(
            shown("2027-05-05", "ja-JP").as_deref(),
            Some("kodomo-no-hi.jpg")
        );
        assert_eq!(shown("2027-05-05", "fr-FR"), None);
        assert_eq!(shown("2027-05-06", "ja-JP"), None);
        for date in ["2026-12-30", "2026-12-31", "2027-01-01", "2027-01-02"] {
            assert_eq!(shown(date, "en-US").as_deref(), Some("winter.jpg"));
            assert_eq!(shown(date, "en-GB"), None);
        }
        assert_eq!(shown("2027-01-03", "en-US"), None);
    }

    #[test]
    fn the_pictures_are_those_of_the_plugin() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/llamas");
        let files = std::fs::read_dir(folder).unwrap();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        let found: BTreeSet<_> = names.filter(|name| name.ends_with(".jpg")).collect();
        let ordinary = (1..=ORDINARY).map(|number| format!("{number}.jpg"));
        let special = EVENTS.iter().map(|event| format!("{}.jpg", event.picture));
        assert_eq!(found, ordinary.chain(special).collect());
    }

    #[test]
    fn answers_the_program() {
        let question = br#"{"date":"2026-12-31","time":"23:59:59","language":"en","locale":"fr-FR",
            "zone":"Europe/Paris","chance":4294967295}"#;
        assert_eq!(answer(question), r#"{"picture":"christmas.jpg"}"#);
        let question = br#"{"date":"2027-01-01","locale":null,"zone":null,"chance":0}"#;
        assert_eq!(answer(question), r#"{"picture":null}"#);
        assert!(answer(b"llama").starts_with(r#"{"error":"#));
    }
}
