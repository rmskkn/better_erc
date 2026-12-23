//! Findings that say the same of different things. Of one check and severity, those whose messages differ only in
//! names and values form one block: the message once, with a gap where they differ, and what each says there. A
//! block names every finding in it, so nothing is hidden behind a count.
//!
//! The text and Markdown reports and the workspace query share this, so that every reader sees the same blocks.
//! JSON and SARIF keep each finding whole.

use crate::meta::Severity;
use std::collections::BTreeMap;

/// What stands in a block's message where its findings differ
pub const GAP: &str = "…";

/// What a list says of one finding
pub struct Statement<'a> {
    pub check: &'a str,
    /// The severity it is shown at
    pub severity: Severity,
    pub message: &'a str,
    /// The names of its subjects and related subjects
    pub names: Vec<&'a str>,
}

/// Findings of one check and severity that say the same
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// The message with a [`GAP`] where the findings differ; of one finding its whole message
    pub message: String,
    /// Never empty, in the order of the list
    pub members: Vec<Member>,
}

/// A finding of a [`Block`]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// Its place in the list
    pub at: usize,
    /// What its message has in each gap, in order
    pub values: Vec<String>,
}

/// The findings whose messages have the same fixed texts
struct Shape<'m> {
    /// The severity, then the place of the check
    order: (Severity, usize),
    texts: Vec<&'m str>,
    members: Vec<Member>,
}

/// The blocks of a list of findings: worst first, and as the list has them within one severity. A check's blocks of
/// one severity follow each other.
pub fn blocks(list: &[Statement]) -> Vec<Block> {
    let mut checks: BTreeMap<(Severity, &str), usize> = BTreeMap::new();
    for s in list {
        let next = checks.len();
        checks.entry((s.severity, s.check)).or_insert(next);
    }
    let mut places: BTreeMap<(Severity, usize, Vec<&str>), usize> = BTreeMap::new();
    let mut found: Vec<Shape> = Vec::new();
    for (at, s) in list.iter().enumerate() {
        let (texts, values) = split(s.message, &s.names);
        let check = checks[&(s.severity, s.check)];
        let place = *places
            .entry((s.severity, check, texts.clone()))
            .or_insert_with(|| {
                found.push(Shape {
                    order: (s.severity, check),
                    texts,
                    members: Vec::new(),
                });
                found.len() - 1
            });
        let values = values.into_iter().map(str::to_owned).collect();
        found[place].members.push(Member { at, values });
    }
    found.sort_by_key(|s| s.order);
    found
        .into_iter()
        .map(|s| block(&s.texts, s.members))
        .collect()
}

/// A block of findings whose messages have `texts` around their values. A value they all have is no difference and
/// goes into the message.
fn block(texts: &[&str], mut members: Vec<Member>) -> Block {
    let mut message = String::new();
    let mut differs = Vec::new();
    for (i, text) in texts.iter().enumerate() {
        message += text;
        let Some(first) = members[0].values.get(i) else {
            continue;
        };
        let same = members.iter().all(|m| m.values[i] == *first);
        message += if same { first } else { GAP };
        differs.push(!same);
    }
    for m in &mut members {
        let mut keep = differs.iter();
        m.values
            .retain(|_| *keep.next().expect("one answer for each value"));
    }
    Block { message, members }
}

/// The fixed texts of a message and the values between them: one text more than values
fn split<'m>(message: &'m str, names: &[&str]) -> (Vec<&'m str>, Vec<&'m str>) {
    let mut texts = Vec::new();
    let mut values = Vec::new();
    let mut from = 0;
    for (start, end) in spans(message, names) {
        texts.push(&message[from..start]);
        values.push(&message[start..end]);
        from = end;
    }
    texts.push(&message[from..]);
    (texts, values)
}

/// Where a message has names and values: the names of its subjects, words with a digit, in capitals or in quotes, a
/// word in brackets after one of them, and lists of them
fn spans(message: &str, names: &[&str]) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    for name in names.iter().filter(|n| !n.is_empty()) {
        let places = message.match_indices(name);
        let whole = places.map(|(at, _)| (at, at + name.len())).filter(|s| {
            let joins = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            !joins(message[..s.0].chars().next_back()) && !joins(message[s.1..].chars().next())
        });
        found.extend(whole);
    }
    let mut at = 0;
    for word in message.split_inclusive(char::is_whitespace) {
        let bare = word.trim_matches(|c: char| c.is_whitespace() || "(),:;.".contains(c));
        if is_value(bare) {
            let start = at + (bare.as_ptr() as usize - word.as_ptr() as usize);
            found.push((start, start + bare.len()));
        }
        at += word.len();
    }
    found.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (start, end) in found {
        match out.last_mut() {
            Some(last) if start <= last.1 || is_list(&message[last.1..start]) => {
                last.1 = last.1.max(end);
            }
            _ => out.push((start, end)),
        }
        let last = out.last_mut().expect("just pushed");
        last.1 += bracketed(&message[last.1..]);
    }
    out
}

/// Whether a word is a value rather than a word of the sentence
fn is_value(word: &str) -> bool {
    let quoted = word.len() > 2
        && ["`", "'", "\""]
            .iter()
            .any(|q| word.starts_with(q) && word.ends_with(q));
    let capitals = word.chars().filter(|c| c.is_uppercase()).count() > 1
        && !word.chars().any(char::is_lowercase);
    quoted || capitals || word.chars().any(|c| c.is_ascii_digit())
}

/// Whether the text between two values makes them one list
fn is_list(between: &str) -> bool {
    matches!(
        between,
        ", " | " and " | " or " | ", and " | ", or " | "/" | " / "
    )
}

/// The length of ` (CP)` or ` (10 kΩ)` at the start of `rest`: a word or a value in brackets that tells more of the
/// name before it
fn bracketed(rest: &str) -> usize {
    let Some(inner) = rest.strip_prefix(" (") else {
        return 0;
    };
    let end = inner.find(')').unwrap_or(0);
    let value = inner.starts_with(|c: char| c.is_ascii_digit());
    let words = inner[..end].split_whitespace().count();
    if words == 1 || (words == 2 && value) {
        2 + end + 1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Severity::{Error, Suggestion, Warning};

    fn of<'a>(
        check: &'a str,
        severity: Severity,
        message: &'a str,
        names: &[&'a str],
    ) -> Statement<'a> {
        Statement {
            check,
            severity,
            message,
            names: names.to_vec(),
        }
    }

    /// Each block's message, and of each member its place and values
    fn told(list: &[Statement]) -> Vec<(String, Vec<(usize, String)>)> {
        blocks(list)
            .into_iter()
            .map(|b| {
                let members = b.members.into_iter();
                let members = members.map(|m| (m.at, m.values.join(" | "))).collect();
                (b.message, members)
            })
            .collect()
    }

    #[test]
    fn one_message_with_other_names_is_one_block() {
        let list = [
            of(
                "IO-1",
                Warning,
                "U6.3 (CP) on NetA: the input floats",
                &["NetA", "U6.3"],
            ),
            of(
                "IO-1",
                Warning,
                "U9.5 (D) on NetB: the input floats",
                &["NetB", "U9.5"],
            ),
        ];
        assert_eq!(
            told(&list),
            [(
                "… on …: the input floats".to_owned(),
                vec![
                    (0, "U6.3 (CP) | NetA".to_owned()),
                    (1, "U9.5 (D) | NetB".to_owned())
                ]
            )]
        );
    }

    #[test]
    fn a_value_all_share_stays_in_the_message() {
        let list = [
            of("RATE-1", Error, "C1 sees 24 V, rated 16 V", &["C1"]),
            of("RATE-1", Error, "C2 sees 24 V, rated 10 V", &["C2"]),
        ];
        assert_eq!(
            told(&list),
            [(
                "… sees 24 V, rated … V".to_owned(),
                vec![(0, "C1 | 16".to_owned()), (1, "C2 | 10".to_owned())]
            )]
        );
    }

    #[test]
    fn lists_of_any_length_are_one_value() {
        let list = [
            of(
                "PAS-1",
                Warning,
                "R1, R2 and R3 have no value",
                &["R1", "R2", "R3"],
            ),
            of("PAS-1", Warning, "R4 and R5 have no value", &["R4", "R5"]),
        ];
        assert_eq!(
            told(&list),
            [(
                "… have no value".to_owned(),
                vec![(0, "R1, R2 and R3".to_owned()), (1, "R4 and R5".to_owned())]
            )]
        );
    }

    #[test]
    fn a_value_in_brackets_belongs_to_the_name_before_it() {
        let list = [
            of(
                "MUX-4",
                Error,
                "PF2 is pulled to GND by R1 (10 kΩ): held",
                &["R1"],
            ),
            of(
                "MUX-4",
                Error,
                "PF2 is pulled to GND by R4 (4.7 kΩ): held",
                &["R4"],
            ),
        ];
        assert_eq!(
            told(&list),
            [(
                "PF2 is pulled to GND by …: held".to_owned(),
                vec![(0, "R1 (10 kΩ)".to_owned()), (1, "R4 (4.7 kΩ)".to_owned())]
            )]
        );
    }

    #[test]
    fn what_reads_differently_stays_apart_and_whole() {
        let list = [
            of("USB-1", Warning, "U1 has no ESD part", &["U1"]),
            of("USB-1", Warning, "U2 is far from its connector", &["U2"]),
            of("USB-2", Warning, "U1 has no ESD part", &["U1"]),
        ];
        let alone = |at: usize| (list[at].message.to_owned(), vec![(at, String::new())]);
        assert_eq!(told(&list), [alone(0), alone(1), alone(2)]);
    }

    #[test]
    fn an_error_is_never_in_or_below_a_lesser_block() {
        let list = [
            of("IO-1", Suggestion, "U1 floats", &["U1"]),
            of("IO-1", Suggestion, "U2 floats", &["U2"]),
            of("IO-2", Warning, "U3 floats", &["U3"]),
            of("IO-1", Error, "U4 floats", &["U4"]),
        ];
        let order: Vec<Vec<usize>> = blocks(&list)
            .into_iter()
            .map(|b| b.members.into_iter().map(|m| m.at).collect())
            .collect();
        assert_eq!(order, [vec![3], vec![2], vec![0, 1]]);
    }

    #[test]
    fn message_and_values_give_each_finding_back() {
        let messages = [
            "Größe von µC1 (VDD) is 3.3 V",
            "Größe von µC2 (IO) is 1.8 V",
        ];
        let list = messages.map(|m| of("LVL-1", Warning, m, &[]));
        for b in blocks(&list) {
            for m in b.members {
                let mut values = m.values.iter();
                let parts: Vec<&str> = b.message.split(GAP).collect();
                let mut back = parts[0].to_owned();
                for text in &parts[1..] {
                    back += values.next().expect("a value for each gap");
                    back += text;
                }
                assert_eq!(back, messages[m.at]);
            }
        }
    }
}
