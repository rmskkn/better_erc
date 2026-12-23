//! `BOM-13` Variant: a part's DNP flag disagrees with its per-variant fields

use crate::meta::*;
use crate::text::{and_list, designators, first_of};
use crate::{Ctx, Finding};
use erc_model::{Board, Field, PartId, PartVariant, Provenance, VariantId};
use erc_parts::mpn::mpn_field;
use std::collections::BTreeMap;

pub struct Bom13;

static META: CheckMeta = CheckMeta {
    id: "BOM-13",
    category: "BOM",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Variant],
    overlaps: &[],
    params: &[],
};

/// Fields written out in a message; the finding carries every part
const NAMES_MAX: usize = 6;

/// Values that say a part is not fitted, as its DNP flag does
const NOT_FITTED: [&str; 6] = ["DNP", "DNF", "DNM", "DNI", "NF", "NP"];

/// What disagrees, one finding each
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Cause {
    /// Fitted in the base design and in no variant
    BaseOnly,
    /// Not fitted in the base design but in every variant
    NotInBase,
    /// Not fitted in a variant that gives it a value, MPN or footprint of its own
    UnusedFields(VariantId),
    /// Fitted in a variant that empties its value or MPN
    EmptyFields(VariantId),
}

/// The parts of a cause, each with the variant's fields that are part of it
type Parts<'b> = Vec<(PartId, Vec<&'b Field>)>;

fn text(field: &Field) -> &str {
    field.value.get().map_or("", |t| t.trim())
}

/// Whether the base design's DNP flag of a part is one that every variant changes
fn against_base(b: &Board, part: PartId) -> Option<Cause> {
    let base = b.fitted(part, None);
    // One variant that differs from the base design is what variants are for
    let turned = b.variants.len() >= 2
        && (0..b.variants.len())
            .map(VariantId::from_index)
            .all(|v| b.fitted(part, Some(v)) != base);
    turned.then_some(if base {
        Cause::BaseOnly
    } else {
        Cause::NotInBase
    })
}

/// The fields a variant changes that do not go with whether it fits the part
fn odd_fields<'b>(b: &'b Board, part: PartId, own: &'b PartVariant) -> Vec<&'b Field> {
    let fitted = b.fitted(part, Some(own.variant));
    let odd = |f: &Field| {
        let now = text(f);
        let base = b.part(part).field(&f.name).unwrap_or_default().trim();
        let orders = f.name == "Value" || mpn_field(&f.name);
        if fitted {
            orders && now.is_empty() && !base.is_empty()
        } else {
            (orders || f.name == "Footprint")
                && !now.is_empty()
                && now != base
                && !NOT_FITTED.iter().any(|w| now.eq_ignore_ascii_case(w))
        }
    };
    own.fields.iter().filter(|f| odd(f)).collect()
}

fn causes<'b>(cx: &Ctx<'b>) -> BTreeMap<Cause, Parts<'b>> {
    let b = cx.board();
    let mut out: BTreeMap<Cause, Parts<'b>> = BTreeMap::new();
    for part in cx.components() {
        if let Some(cause) = against_base(b, part) {
            out.entry(cause).or_default().push((part, Vec::new()));
        }
        for own in &b.part(part).variants {
            let odd = odd_fields(b, part, own);
            if odd.is_empty() {
                continue;
            }
            let cause = if b.fitted(part, Some(own.variant)) {
                Cause::EmptyFields(own.variant)
            } else {
                Cause::UnusedFields(own.variant)
            };
            out.entry(cause).or_default().push((part, odd));
        }
    }
    out
}

impl Cause {
    /// The message and the fix
    fn told(self, cx: &Ctx, parts: &Parts) -> (String, &'static str) {
        let b = cx.board();
        let refs = designators(cx, parts.iter().map(|(p, _)| *p));
        let variants = || {
            let names: Vec<&str> = b.variants.iter().map(|v| v.name.as_str()).collect();
            and_list(&names)
        };
        let name = |v: VariantId| &b.variants[v.index()].name;
        let fields = |shown: &dyn Fn(&Field) -> String| {
            let all: Vec<String> = parts
                .iter()
                .flat_map(|(p, fields)| fields.iter().map(move |f| (*p, *f)))
                .map(|(p, f)| format!("{} {}", b.part(p).designator, shown(f)))
                .collect();
            first_of(&all, NAMES_MAX)
        };
        match self {
            Cause::BaseOnly => (
                format!(
                    "{refs}: fitted in the base design but in none of the variants {}, so a BOM or placement file made without a variant places what no variant has",
                    variants()
                ),
                "set the DNP attribute in the base design too, or export the BOM and the placement file for each variant",
            ),
            Cause::NotInBase => (
                format!(
                    "{refs}: not fitted in the base design but in each of the variants {}, so a BOM or placement file made without a variant leaves out what every variant has",
                    variants()
                ),
                "clear the DNP attribute in the base design, or export the BOM and the placement file for each variant",
            ),
            Cause::UnusedFields(v) => (
                format!(
                    "{refs}: not fitted in the variant {}, which still gives it fields of its own: {}",
                    name(v),
                    fields(&|f| format!("{} {}", f.name, text(f)))
                ),
                "clear the variant's DNP attribute if it fits the part, else remove the variant's fields",
            ),
            Cause::EmptyFields(v) => (
                format!(
                    "{refs}: fitted in the variant {}, which empties what the base design states: {}",
                    name(v),
                    fields(&|f| f.name.clone())
                ),
                "fill the variant's field in, or set the variant's DNP attribute",
            ),
        }
    }

    /// Tells the findings over the same parts apart
    fn key(self, b: &Board) -> String {
        match self {
            Cause::BaseOnly => "base only".to_owned(),
            Cause::NotInBase => "not in base".to_owned(),
            Cause::UnusedFields(v) => format!("unused {}", b.variants[v.index()].name),
            Cause::EmptyFields(v) => format!("empty {}", b.variants[v.index()].name),
        }
    }
}

impl Check for Bom13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts whose base DNP flag every variant contradicts, and those a variant leaves out but gives a value, MPN
    /// or footprint, or fits with an emptied value or MPN. All variants are read, whichever is checked.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        causes(cx)
            .into_iter()
            .map(|(cause, parts)| {
                let (message, fix) = cause.told(cx, &parts);
                let mut f = cx
                    .finding(&META)
                    .parts(parts.iter().map(|(p, _)| *p))
                    .key(cause.key(b))
                    .message(message)
                    .fix(fix);
                for (p, fields) in &parts {
                    let part = b.part(*p);
                    let drawn = || Provenance::Schematic {
                        file: b.sheet(part.sheet).file.clone(),
                    };
                    let source = part
                        .flags
                        .dnp
                        .resolve()
                        .map_or_else(drawn, |d| d.source.clone());
                    let fitted = if part.flags.fitted() { "no" } else { "yes" };
                    f = f.fact(format!("{} base DNP", part.designator), fitted, source);
                    for field in fields {
                        let name = format!("{} variant {}", part.designator, field.name);
                        let source = field
                            .value
                            .resolve()
                            .map_or_else(drawn, |t| t.source.clone());
                        f = f
                            .fact(name.clone(), text(field), source)
                            .input(name, text(field));
                    }
                }
                f.build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Bom13));

#[cfg(test)]
mod tests {
    // Two variants. R1, R2: fitted in the base design, in neither variant. R3: the other way round. R4: not fitted
    // in one variant, which gives it another value. R5: fitted in it with its MPN emptied. Right: R6 left out by one
    // variant, R7 with another value in one, R8 left out with its base value stated again, R9 fitted nowhere,
    // R10 left out with DNI as its MPN.
    #[test]
    fn flags_and_fields() {
        assert_eq!(
            crate::testing::fingerprints(&super::Bom13, "bom-13_variant_flags"),
            [
                "BOM-13:part R1|part R2",
                "BOM-13:part R3",
                "BOM-13:part R4",
                "BOM-13:part R5",
            ]
        );
    }
}
