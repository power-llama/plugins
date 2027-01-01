//! Where the user is, from what the system says: its time zone, and its language with its country.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hemisphere {
    North,
    /// Christmas is in summer.
    South,
}

/// The time zone tells where the computer is. Without one, the country of the language does.
pub fn hemisphere(zone: Option<&str>, locale: Option<&str>) -> Hemisphere {
    let zone = zone.unwrap_or_default();
    let is_south = if SOUTH.contains(&zone) || SOUTH_AREAS.iter().any(|area| zone.starts_with(area))
    {
        true
    } else if zone.contains('/') && !zone.starts_with("Etc/") {
        false
    } else {
        let country = locale.and_then(|locale| parts(locale).1);
        country.is_some_and(|country| SOUTH_COUNTRIES.split(' ').any(|c| c == country))
    };
    if is_south {
        Hemisphere::South
    } else {
        Hemisphere::North
    }
}

/// Whether a locale is one of a list: the same language in the same country.
pub fn is_in(locale: &str, list: &[&str]) -> bool {
    list.iter().any(|one| parts(one) == parts(locale))
}

/// The language and the country of `zh-Hans-CN`.
fn parts(locale: &str) -> (&str, Option<&str>) {
    let mut parts = locale.split('-');
    let language = parts.next().unwrap_or_default();
    // Two letters, or the three digits of a region such as `es-419`. Four letters are a script.
    let country = parts.find(|part| matches!(part.len(), 2 | 3));
    (language, country)
}

/// South of the equator, from the list of the IANA (`zone.tab`, and the old names of `backward`).
const SOUTH_AREAS: [&str; 5] = [
    "America/Argentina/",
    "Antarctica/",
    "Australia/",
    "Brazil/",
    "Chile/",
];

const SOUTH: [&str; 96] = [
    "Africa/Blantyre",
    "Africa/Brazzaville",
    "Africa/Bujumbura",
    "Africa/Dar_es_Salaam",
    "Africa/Gaborone",
    "Africa/Harare",
    "Africa/Johannesburg",
    "Africa/Kigali",
    "Africa/Kinshasa",
    "Africa/Luanda",
    "Africa/Lubumbashi",
    "Africa/Lusaka",
    "Africa/Maputo",
    "Africa/Maseru",
    "Africa/Mbabane",
    "Africa/Nairobi",
    "Africa/Windhoek",
    "America/Araguaina",
    "America/Asuncion",
    "America/Bahia",
    "America/Belem",
    "America/Buenos_Aires",
    "America/Campo_Grande",
    "America/Catamarca",
    "America/Cordoba",
    "America/Coyhaique",
    "America/Cuiaba",
    "America/Eirunepe",
    "America/Fortaleza",
    "America/Guayaquil",
    "America/Jujuy",
    "America/La_Paz",
    "America/Lima",
    "America/Maceio",
    "America/Manaus",
    "America/Mendoza",
    "America/Montevideo",
    "America/Noronha",
    "America/Porto_Acre",
    "America/Porto_Velho",
    "America/Punta_Arenas",
    "America/Recife",
    "America/Rio_Branco",
    "America/Rosario",
    "America/Santarem",
    "America/Santiago",
    "America/Sao_Paulo",
    "Asia/Dili",
    "Asia/Jakarta",
    "Asia/Jayapura",
    "Asia/Makassar",
    "Asia/Pontianak",
    "Asia/Ujung_Pandang",
    "Atlantic/South_Georgia",
    "Atlantic/St_Helena",
    "Atlantic/Stanley",
    "Indian/Antananarivo",
    "Indian/Chagos",
    "Indian/Christmas",
    "Indian/Cocos",
    "Indian/Comoro",
    "Indian/Kerguelen",
    "Indian/Mahe",
    "Indian/Mauritius",
    "Indian/Mayotte",
    "Indian/Reunion",
    "NZ",
    "NZ-CHAT",
    "Pacific/Apia",
    "Pacific/Auckland",
    "Pacific/Bougainville",
    "Pacific/Chatham",
    "Pacific/Easter",
    "Pacific/Efate",
    "Pacific/Enderbury",
    "Pacific/Fakaofo",
    "Pacific/Fiji",
    "Pacific/Funafuti",
    "Pacific/Galapagos",
    "Pacific/Gambier",
    "Pacific/Guadalcanal",
    "Pacific/Kanton",
    "Pacific/Marquesas",
    "Pacific/Nauru",
    "Pacific/Niue",
    "Pacific/Norfolk",
    "Pacific/Noumea",
    "Pacific/Pago_Pago",
    "Pacific/Pitcairn",
    "Pacific/Port_Moresby",
    "Pacific/Rarotonga",
    "Pacific/Samoa",
    "Pacific/Tahiti",
    "Pacific/Tongatapu",
    "Pacific/Wallis",
    "US/Samoa",
];

/// Those that are all or nearly all there.
const SOUTH_COUNTRIES: &str = "AO AQ AR AS AU BI BO BR BW CC CD CG CK CL CX EC FJ FK GS ID IO KE KM LS MG MU MW MZ NA NC NF NR NU NZ PE PF PG PN PY RE RW SB SC SH SZ TF TK TL TO TV TZ UY VU WF WS YT ZA ZM ZW";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_hemisphere() {
        for (zone, locale, south) in [
            (Some("Europe/Paris"), Some("fr-FR"), false),
            (Some("Australia/Sydney"), Some("en-AU"), true),
            (Some("America/Argentina/Ushuaia"), None, true),
            (Some("America/New_York"), None, false),
            (Some("NZ"), None, true),
            // The computer is there, whatever its language.
            (Some("Indian/Reunion"), Some("fr-FR"), true),
            (Some("Europe/Paris"), Some("pt-BR"), false),
            // Nothing but the language.
            (Some("Etc/UTC"), Some("en-NZ"), true),
            (Some("UTC"), Some("en-GB"), false),
            (None, Some("pt-BR"), true),
            (None, Some("ja"), false),
            (None, None, false),
        ] {
            let expected = if south {
                Hemisphere::South
            } else {
                Hemisphere::North
            };
            assert_eq!(hemisphere(zone, locale), expected, "{zone:?} {locale:?}");
        }
    }

    #[test]
    fn compares_whole_locales() {
        assert!(is_in("en-US", &["fr-FR", "en-US"]));
        assert!(!is_in("en-GB", &["en-US"]) && !is_in("en", &["en-US"]));
        assert!(!is_in("fr-CA", &["en-CA"]));
        assert!(is_in("zh-Hans-CN", &["zh-CN"]));
    }
}
