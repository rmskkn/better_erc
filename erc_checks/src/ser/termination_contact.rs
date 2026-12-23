//! What the symbol of a relay says of its contact and of its rest state: which contact is used, and whether it latches.

use crate::Ctx;
use erc_model::{NetId, PartId, PinId};

/// The state of a contact while the coil or the LED has no current
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Contact {
    Open,
    Closed,
}

/// The description, keywords and value of a part
fn text(cx: &Ctx, part: PartId) -> String {
    let b = cx.board();
    let symbol = b.part(part).symbol.map(|s| &b.symbols[s.index()]);
    format!(
        "{} {} {} {}",
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        cx.view().field(part, "Description").unwrap_or(""),
        cx.view().value_text(part).unwrap_or(""),
    )
}

/// `text` as words in lower case with one space between them: `SPST-NO` is `spst no`
fn words(text: &str) -> String {
    let words: Vec<String> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    format!(" {} ", words.join(" "))
}

/// Whether the text of a part has `word`, in lower case, as a whole word
pub(super) fn says(cx: &Ctx, part: PartId, word: &str) -> bool {
    words(&text(cx, part)).contains(&format!(" {word} "))
}

/// Whether a relay keeps its contact without power, or `None` where its text does not say
pub(super) fn latches(cx: &Ctx, relay: PartId) -> Option<bool> {
    latching_text(&text(cx, relay))
}

fn latching_text(text: &str) -> Option<bool> {
    let words = words(text);
    let any = |list: &[&str]| list.iter().any(|w| words.contains(w));
    if any(&[
        " non latch",
        " nonlatch",
        " monostable ",
        " single side stable ",
    ]) {
        Some(false)
    } else if any(&[" latch", " bistable "]) {
        Some(true)
    } else {
        None
    }
}

/// The contact of a part that has one kind of contact, by its text
pub(super) fn contact_text(cx: &Ctx, part: PartId) -> Option<Contact> {
    single_contact(&text(cx, part))
}

fn single_contact(text: &str) -> Option<Contact> {
    let words = words(text);
    let any = |list: &[&str]| list.iter().any(|w| words.contains(w));
    if any(&[" spdt ", " dpdt ", " form c ", " changeover "]) {
        return None;
    }
    // `NO` and `NC` in capitals only: "no" is a word too
    let short = |wanted: &str| {
        text.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w == wanted)
    };
    let open = short("NO")
        || any(&[
            " normally open ",
            " closing contact",
            " make contact",
            " form a ",
        ]);
    let closed = short("NC")
        || any(&[
            " normally closed ",
            " opening contact",
            " break contact",
            " form b ",
        ]);
    match (open, closed) {
        (true, false) => Some(Contact::Open),
        (false, true) => Some(Contact::Closed),
        _ => None,
    }
}

/// The contact of a relay between two nets: by the pins on them, named `NO` or `NC` or numbered as EN 50005 has it
/// beside a coil `A1`, `A2`, else by the relay's text. `None` where neither says.
pub(super) fn contact(cx: &Ctx, relay: PartId, nets: [NetId; 2]) -> Option<Contact> {
    let b = cx.board();
    let pins = &b.part(relay).pins;
    let on = |net: NetId| -> Vec<PinId> {
        let of_net = pins.iter().copied().filter(|p| b.pin(*p).net == Some(net));
        of_net.collect()
    };
    let numbered = pins.iter().any(|p| b.pin(*p).number == "A1");
    let kind = |pin: PinId| -> Option<Contact> {
        let pin = b.pin(pin);
        contact_of_pin(&pin.name, numbered.then_some(pin.number.as_str()))
    };
    let kinds: Vec<Contact> = nets.into_iter().flat_map(on).filter_map(kind).collect();
    match (
        kinds.contains(&Contact::Open),
        kinds.contains(&Contact::Closed),
    ) {
        (true, false) => Some(Contact::Open),
        (false, true) => Some(Contact::Closed),
        (true, true) => None,
        (false, false) => contact_text(cx, relay),
    }
}

/// The contact a pin belongs to alone. By EN 50005 a contact's second digit is 1 and 2 for a break contact, 3 and 4
/// for a make contact, and 1, 2 and 4 for a changeover contact with 1 as its common pin.
fn contact_of_pin(name: &str, number: Option<&str>) -> Option<Contact> {
    let name = name.to_uppercase();
    if name.starts_with("NO") {
        return Some(Contact::Open);
    }
    if name.starts_with("NC") {
        return Some(Contact::Closed);
    }
    let digits = number.filter(|n| n.len() == 2 && n.bytes().all(|c| c.is_ascii_digit()))?;
    match digits.as_bytes()[1] {
        b'2' => Some(Contact::Closed),
        b'3' | b'4' => Some(Contact::Open),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latching_as_kicad_symbols_say_it() {
        let cases = [
            ("DPDT (2 Form C), non-latching, through hole", Some(false)),
            ("Relay SPDT, monostable, EN50005", Some(false)),
            ("Miniature 2-pole relay, Single-side Stable", Some(false)),
            (
                "DPDT (2 Form C), double coil latching, through hole",
                Some(true),
            ),
            ("Relay Dual Pole Bistable", Some(true)),
            ("3V DC, 2 Latching Polarized Coils", Some(true)),
            ("Omron G5Q relay, SPST-NO, 10A", None),
        ];
        for (text, want) in cases {
            assert_eq!(latching_text(text), want, "{text}");
        }
    }

    #[test]
    fn contact_as_kicad_symbols_say_it() {
        let cases = [
            ("Omron G5Q relay, SPST-NO, 10A", Some(Contact::Open)),
            ("reed relay, SPST, Closing Contact", Some(Contact::Open)),
            ("Solid state relay, 1 Form A", Some(Contact::Open)),
            ("Relay SPST, normally closed", Some(Contact::Closed)),
            ("reed relay, SPST, Opening Contact", Some(Contact::Closed)),
            ("photoMOS, 1 Form B", Some(Contact::Closed)),
            ("Relay SPDT, NO and NC contact", None),
            ("Miniature relay, no diode", None),
        ];
        for (text, want) in cases {
            assert_eq!(single_contact(text), want, "{text}");
        }
    }

    #[test]
    fn pins_of_a_contact() {
        let cases = [
            ("NO", None, Some(Contact::Open)),
            ("NC1", None, Some(Contact::Closed)),
            ("COM", None, None),
            ("", Some("11"), None),
            ("", Some("12"), Some(Contact::Closed)),
            ("", Some("14"), Some(Contact::Open)),
            ("", Some("23"), Some(Contact::Open)),
            ("", Some("A1"), None),
            ("", None, None),
        ];
        for (name, number, want) in cases {
            assert_eq!(contact_of_pin(name, number), want, "{name} {number:?}");
        }
    }
}
