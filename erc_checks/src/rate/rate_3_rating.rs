//! What `RATE-3` and `RATE-20` share: the power a resistor is rated for.

use super::diode_source::rating;
use super::rate_11_supply::part_number;
use crate::Ctx;
use crate::component::{candidates, default_var, quantity, stated};
use crate::finding::FindingBuilder;
use erc_analysis::value::format_si;
use erc_model::{PartId, Provenance, Unit};

/// The parts snapshot's key of a resistor's power rating
const POWER: &str = "power";

/// The power a resistor is rated for
pub(super) struct RatedPower {
    pub watts: f64,
    /// `RC1206FR-07120RL rated power`, `R3 Power field`
    name: String,
    source: Provenance,
}

impl RatedPower {
    /// The lowest rating the parts snapshot has for the part's MPNs, else its datasheet's, else the `Power` field or
    /// the board's default for it
    pub(super) fn of(cx: &Ctx, part: PartId) -> Option<RatedPower> {
        let mpns = candidates(cx, part);
        let lowest = mpns
            .iter()
            .filter_map(|c| Some((c.number(POWER)?, c)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((watts, mpn)) = lowest {
            return Some(RatedPower {
                watts,
                name: format!("{} rated power", mpn.mpn),
                source: mpn.source(POWER),
            });
        }
        if let Some(limit) = rating(cx, part, "power_max") {
            return Some(RatedPower {
                watts: limit.value,
                name: format!("{} rated power", part_number(cx, part)),
                source: limit.source,
            });
        }
        let reference = &cx.board().part(part).designator;
        let field = stated(cx, part, "Power", default_var(reference, "Power"))?;
        Some(RatedPower {
            watts: quantity(&field.text, Unit::Watt)?,
            name: format!("{reference} rated power ({})", field.from),
            source: field.source,
        })
    }

    pub(super) fn state<'c, 'a>(&self, f: FindingBuilder<'c, 'a>) -> FindingBuilder<'c, 'a> {
        f.fact(
            self.name.as_str(),
            format_si(self.watts, Unit::Watt),
            self.source.clone(),
        )
        .input(self.name.as_str(), self.watts)
    }
}
