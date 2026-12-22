//! Part number patterns: literal text with `*`, `?` and `[AB]`, compared without case

use std::collections::BTreeSet;

/// The fewest literal characters a pattern starts with, so that no entry claims a whole maker's range
pub const LITERAL_MIN: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    /// One of these characters
    One(BTreeSet<char>),
    /// `?`: any one character
    Any,
    /// `*`: any run of characters, also none
    Run,
}

impl Piece {
    fn takes(&self, c: char) -> bool {
        match self {
            Piece::One(set) => set.contains(&c),
            Piece::Any | Piece::Run => true,
        }
    }

    /// Whether some character fits both
    #[cfg(test)]
    fn meets(&self, other: &Piece) -> bool {
        match (self, other) {
            (Piece::One(a), Piece::One(b)) => !a.is_disjoint(b),
            _ => true,
        }
    }
}

/// A part number pattern
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    /// As the file writes it
    pub text: String,
    pieces: Vec<Piece>,
    /// How many literal characters it starts with
    pub literal: usize,
}

impl Pattern {
    /// Reads a pattern; the error says what is wrong with it
    pub fn parse(text: &str) -> Result<Pattern, String> {
        let mut pieces = Vec::new();
        let mut literal = 0;
        let mut only_literal = true;
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            let piece = match c {
                '*' => Piece::Run,
                '?' => Piece::Any,
                '[' => Piece::One(set(&mut chars)?),
                ']' => return Err("a `]` without its `[`".to_owned()),
                c if c.is_whitespace() => return Err("a space in a part number".to_owned()),
                c => Piece::One(BTreeSet::from([c.to_ascii_uppercase()])),
            };
            only_literal &= !matches!(c, '*' | '?' | '[');
            literal += usize::from(only_literal);
            pieces.push(piece);
        }
        if literal < LITERAL_MIN {
            return Err(format!(
                "a pattern starts with at least {LITERAL_MIN} literal characters"
            ));
        }
        Ok(Pattern {
            text: text.to_owned(),
            pieces,
            literal,
        })
    }

    /// Whether the whole part number fits
    pub fn matches(&self, number: &str) -> bool {
        let number: Vec<char> = number.chars().map(|c| c.to_ascii_uppercase()).collect();
        // The positions in the number the pieces so far can end at
        let mut ends = vec![false; number.len() + 1];
        ends[0] = true;
        for piece in &self.pieces {
            let mut run = false;
            ends = (0..ends.len())
                .map(|i| {
                    if *piece == Piece::Run {
                        run |= ends[i];
                        run
                    } else {
                        i > 0 && ends[i - 1] && piece.takes(number[i - 1])
                    }
                })
                .collect();
        }
        ends[number.len()]
    }

    /// Whether some part number fits both patterns
    #[cfg(test)]
    pub fn overlaps(&self, other: &Pattern) -> bool {
        let (a, b) = (&self.pieces, &other.pieces);
        // Whether one text can end at piece i of `a` and piece j of `b`
        let mut both = vec![vec![false; b.len() + 1]; a.len() + 1];
        both[0][0] = true;
        for i in 0..=a.len() {
            for j in 0..=b.len() {
                if !both[i][j] {
                    continue;
                }
                let (p, q) = (a.get(i), b.get(j));
                if p == Some(&Piece::Run) {
                    both[i + 1][j] = true;
                }
                if q == Some(&Piece::Run) {
                    both[i][j + 1] = true;
                }
                let (Some(p), Some(q)) = (p, q) else {
                    continue;
                };
                if p.meets(q) {
                    let i = i + usize::from(*p != Piece::Run);
                    let j = j + usize::from(*q != Piece::Run);
                    both[i][j] = true;
                }
            }
        }
        both[a.len()][b.len()]
    }
}

/// The characters of a set, its `[` already taken
fn set(chars: &mut std::str::Chars) -> Result<BTreeSet<char>, String> {
    let mut set = BTreeSet::new();
    for c in chars {
        match c {
            ']' if set.is_empty() => return Err("an empty `[]`".to_owned()),
            ']' => return Ok(set),
            c if c.is_ascii_alphanumeric() => set.insert(c.to_ascii_uppercase()),
            c => return Err(format!("`{c}` in a set: it lists letters and digits")),
        };
    }
    Err("a `[` without its `]`".to_owned())
}

#[cfg(test)]
mod tests {
    use super::Pattern;

    fn p(text: &str) -> Pattern {
        Pattern::parse(text).unwrap()
    }

    #[test]
    fn matches_whole_part_numbers() {
        for (pattern, number) in [
            ("TLV702*", "TLV70233DBVR"),
            ("TLV702*", "tlv702"),
            ("STM32G0[BC]1*", "STM32G0C1CET6N"),
            ("BC8?7B*", "BC847BS,115"),
            ("BC8*7B*", "BC847BPN"),
            ("LT8304IS8E#PBF", "LT8304IS8E#PBF"),
        ] {
            assert!(p(pattern).matches(number), "{pattern} on {number}");
        }
        for (pattern, number) in [
            ("TLV702*", "TLV70"),
            ("TLV702*", "XTLV70233"),
            ("STM32G0[BC]1*", "STM32G071CBT6"),
            ("BC8?7B", "BC87B"),
            ("BSS138", "BSS138W"),
        ] {
            assert!(!p(pattern).matches(number), "{pattern} on {number}");
        }
    }

    #[test]
    fn literal_prefix() {
        assert_eq!(p("TLV702*").literal, 6);
        assert_eq!(p("STM32G0[BC]1*").literal, 7);
        assert_eq!(p("BSS138").literal, 6);
    }

    #[test]
    fn overlaps() {
        for (a, b) in [
            ("TLV702*", "TLV70233*"),
            ("SMF22[AC]*", "SMF22CA*"),
            ("ABC*X", "ABCY*"),
            ("ABC?", "ABC*"),
        ] {
            assert!(p(a).overlaps(&p(b)) && p(b).overlaps(&p(a)), "{a} and {b}");
        }
        for (a, b) in [
            ("SMF20A*", "SMF22A*"),
            ("SMF22[AC]*", "SMF22V*"),
            ("ABC?", "ABC"),
            ("ABC*X", "ABC*Y"),
        ] {
            assert!(
                !p(a).overlaps(&p(b)) && !p(b).overlaps(&p(a)),
                "{a} and {b}"
            );
        }
    }

    #[test]
    fn refused() {
        for text in [
            "", "*", "TL*", "[AB]CDE", "TLV[70", "TLV[]", "TLV70]", "TLV 702", "TLV[*]",
        ] {
            assert!(Pattern::parse(text).is_err(), "{text}");
        }
    }
}
