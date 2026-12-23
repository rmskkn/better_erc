//! The output voltage a fixed regulator's part number states: written out (`AMS1117-3.3`, `AP2112K-3.3TRG1`,
//! `LM2596S-5.0`), or in the digits of a family whose numbering is known (`TLV70233`, `LD1117S33`, `MCP1700-3302E`,
//! `XC6206P332MR`, `LM7805`). A number that states none, an adjustable part and a text that states two voltages read
//! as nothing.

use crate::power::voltage_token;

/// The lowest output a family code is read as, volts: `01` marks the adjustable part (`TLV76701`, `TPS73601`)
const OUTPUT_VOLTS_MIN: f64 = 0.8;

/// Part numbers up to the two digits that are the output in tenths of a volt, by the ordering information of the
/// datasheet named at the row. An adjustable part has letters there, or `01`; a third digit (`TLV707285`, 2.85 V) is
/// not read.
const TENTHS: &[&str] = &[
    "TLV700",     // TI SLVSA00
    "TLV702",     // TI SLVSAG6
    "TLV703",     // TI SBVS305
    "TLV705",     // TI SBVS151
    "TLV707",     // TI SBVS153
    "TLV713",     // TI SBVS195
    "TLV733",     // TI SBVS235
    "TLV740",     // TI SBVS401
    "TLV743",     // TI SBVS310
    "TLV755",     // TI SBVS320
    "TLV757",     // TI SBVS322
    "TLV767",     // TI SLVSE84
    "TPS736",     // TI SBVS038
    "TPS782",     // TI SBVS115
    "TPS793",     // TI SLVS348
    "TPS795",     // TI SLVS350
    "TLV1117LV",  // TI SBVS160
    "LD1117S",    // ST DocID2572
    "LD1117D",    // ST DocID2572
    "LD1117DT",   // ST DocID2572
    "LD1117V",    // ST DocID2572
    "NCP1117ST",  // onsemi NCP1117/D
    "NCP1117DT",  // onsemi NCP1117/D
    "NCP1117IST", // onsemi NCP1117/D
    "NCP1117IDT", // onsemi NCP1117/D
    "HT73",       // Holtek HT73XX Rev 1.30
    "HT75",       // Holtek HT75xx-1 Rev 2.30
];

/// Families whose next word starts with the output in tenths of a volt, `0` for a fixed output and `2` for the 2 %
/// tolerance (`MCP1700T-3302E`)
const TENTHS_NEXT: &[&str] = &[
    "MCP1700", // Microchip DS20001826
    "MCP1702", // Microchip DS22008
    "MCP1703", // Microchip DS22049, MCP1703A DS20005122
];

/// Part numbers of the 78xx family up to the two digits that are the output in volts
const VOLTS_78: &[&str] = &[
    "L78",   // ST DS0422
    "L78L",  // ST DS0424
    "L78M",  // ST DS0425
    "LM78",  // TI SNOSBT0
    "LM78L", // TI SNVS754
    "LM78M", // TI SNVS090
    "MC78",  // onsemi MC7800/D
    "MC78L", // onsemi MC78L00A/D
    "MC78M", // onsemi MC78M00/D
    "UA78",  // TI SLVS056
    "UA78L", // TI SLVS010
    "UA78M", // TI SLVS059
];

/// The outputs of the 78xx family, volts. Other digits are no whole volts: `UA78L02` is 2.6 V, `L7885` 8.5 V,
/// `LM78L62` 6.2 V and `UA78M33` 3.3 V.
const SERIES_78_VOLTS: &[u32] = &[5, 6, 8, 9, 10, 12, 15, 18, 24];

/// What follows a number that is no output voltage: a current, a frequency, a size
const OTHER_UNITS: &[&str] = &[
    "A", "MA", "UA", "W", "MW", "HZ", "KHZ", "MHZ", "GHZ", "M", "K", "R", "MM", "MIL", "U", "UF",
    "UH", "N", "NF", "NH", "P", "PF", "X", "C",
];

/// What separates the words of a part number or a value
const SEPARATORS: [char; 8] = [' ', '-', '_', '/', ',', '(', ')', '@'];

/// The output voltage in a regulator's part number or value, volts
pub fn fixed_output(text: &str) -> Option<f64> {
    let text = text.to_uppercase();
    let words: Vec<&str> = text.split(SEPARATORS).filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| w.starts_with("ADJ")) {
        return None;
    }
    if let ["R", code, ..] = words[..]
        && let Some(volts) = recom(code)
    {
        return Some(volts);
    }
    let mut found = Vec::new();
    for (i, word) in words.iter().enumerate() {
        found.extend(family(word, words.get(i + 1).copied()));
        found.extend(written(word, i == 0));
    }
    let first = *found.first()?;
    // `OKI-78SR-5/1.5-W36-C`: the current follows the output
    let current = text.split_once('/').is_some_and(|(before, _)| {
        before
            .rsplit(SEPARATORS)
            .next()
            .is_some_and(|w| w.parse::<u32>().is_ok())
    });
    if current {
        return None;
    }
    found
        .iter()
        .all(|v| (v - first).abs() < 1e-9)
        .then_some(first)
}

/// A voltage written with decimals: `3V3`, `3.3V`, and after the part number `3.3`, `3.3TRG1`
fn written(word: &str, leads: bool) -> Option<f64> {
    if word.starts_with(|c: char| c.is_ascii_digit())
        && !word.ends_with(|c: char| c.is_ascii_digit())
        && !word.contains('.')
    {
        // `5V`: as often an input or a rating
        return None;
    }
    if let Some((volts, false)) = voltage_token(word, false) {
        return Some(volts);
    }
    if leads {
        return None;
    }
    let (whole, rest) = word.split_once('.')?;
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (decimals, suffix) = rest.split_at(digits);
    let number = matches!(whole.len(), 1 | 2)
        && whole.chars().all(|c| c.is_ascii_digit())
        && matches!(digits, 1 | 2);
    let ends = suffix.is_empty()
        || suffix.starts_with(|c: char| c.is_ascii_alphabetic()) && !OTHER_UNITS.contains(&suffix);
    (number && ends)
        .then(|| format!("{whole}.{decimals}").parse().ok())
        .flatten()
}

/// The voltage in the digits of a known family's part number, with the word after it (`MCP1700`, `3302E`)
fn family(word: &str, next: Option<&str>) -> Option<f64> {
    let from_tenths = |n: u32| Some(f64::from(n) / 10.0).filter(|v| *v >= OUTPUT_VOLTS_MIN);
    let tenths = |digits: &str| two_digits(digits).and_then(from_tenths);
    if TENTHS_NEXT.iter().any(|p| word.starts_with(p)) {
        return tenths(next?.get(..4)?.strip_suffix("02")?);
    }
    // TI SLVS561: `TLV1117-33CDCYR`, the output, then `C` or `I` for the temperature range
    if word == "TLV1117" {
        let next = next?;
        let range = next.trim_start_matches(|c: char| c.is_ascii_digit());
        return (range.is_empty() || range.starts_with(['C', 'I']))
            .then(|| tenths(next))
            .flatten();
    }
    // Torex ETR03005: the output, then `1` or `2` for the accuracy in percent
    if let Some(code) = word.strip_prefix("XC6206P") {
        return tenths(code.get(..3)?.strip_suffix(['1', '2'])?);
    }
    let code_after = |prefixes: &[&str]| {
        prefixes
            .iter()
            .find_map(|p| two_digits(word.strip_prefix(p)?))
    };
    if let Some(volts) = code_after(VOLTS_78) {
        return SERIES_78_VOLTS.contains(&volts).then(|| f64::from(volts));
    }
    code_after(TENTHS).and_then(from_tenths)
}

/// The output in the second word of a RECOM converter in the 78xx outline: `78E5.0` of `R-78E5.0-0.5`, whose last
/// number is the current (R-78E-0.5 datasheet, selection guide)
fn recom(code: &str) -> Option<f64> {
    code.strip_prefix("78")?
        .trim_start_matches(|c: char| c.is_ascii_alphabetic())
        .parse()
        .ok()
}

/// The number of exactly two digits a text starts with
fn two_digits(text: &str) -> Option<u32> {
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    (digits == 2).then(|| text[..2].parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::fixed_output;

    #[test]
    fn stated_outputs() {
        for (text, volts) in [
            ("AMS1117-3.3", 3.3),
            ("AP2112K-3.3TRG1", 3.3),
            ("LP5907MFX-1.8/NOPB", 1.8),
            ("MIC5504-3.3YM5", 3.3),
            ("LM2596S-5.0", 5.0),
            ("LDO 3V3", 3.3),
            ("3.3V", 3.3),
            ("TLV70233", 3.3),
            ("TLV70233DBVR", 3.3),
            ("TLV75518PDBVR", 1.8),
            ("LD1117S33TR", 3.3),
            ("LD1117DT50", 5.0),
            ("TLV1117LV33DCYR", 3.3),
            ("TLV1117-33CDCYR", 3.3),
            ("TLV1117-50IDCYR", 5.0),
            ("NCP1117ST33T3G", 3.3),
            ("NCP1117IDT50T4G", 5.0),
            ("TLV76750DRVR", 5.0),
            ("HT7333-A", 3.3),
            ("HT7550-1", 5.0),
            ("MCP1700T-3302E/TT", 3.3),
            ("MCP1703-5002E", 5.0),
            ("XC6206P332MR", 3.3),
            ("XC6206P301MR", 3.0),
            ("LM7805CT", 5.0),
            ("L78L12ACZ", 12.0),
            ("UA78M08CDCYR", 8.0),
            ("R-78E5.0-0.5", 5.0),
            ("R-78E3.3-1.0", 3.3),
            ("R-78E12-0.5", 12.0),
        ] {
            assert_eq!(fixed_output(text), Some(volts), "{text}");
        }
    }

    #[test]
    fn nothing_stated() {
        for text in [
            "",
            "LDO",
            "AMS1117-ADJ",
            "TPS62A01",
            "TLV75801PDBVR",
            "TLV76701DRVR",
            "TPS73601DBVR",
            "TPS79301DBVR",
            "TPS79501DCQR",
            "TLV707285DQNR",
            "TLV1117CDCYR",
            "TLV1117 10V",
            "LD1117STR",
            "LD1117DTTR",
            "NCP1117STAT3G",
            "NCP1117DT285RKG",
            "UA78L02ACLP",
            "L7885CV",
            "HT75A0-1",
            "MCP1700",
            "LMR51430",
            "LM2596S-12",
            "AP63203 5V",
            "Buck 1.5A",
            "LMR33630-2.1MHZ",
            "LDO 2.5-5.5V",
            "TPS78001",
            "OKI-78SR-5/1.5-W36-C",
        ] {
            assert_eq!(fixed_output(text), None, "{text}");
        }
    }
}
