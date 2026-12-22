//! `I2C-21` Bus capacitance over 400 pF

use super::i2c_capacitance::{
    BUS_SPEED, CABLE_CAPACITANCE, PIN_CAPACITANCE, TRACE_CAPACITANCE, assumed, breakdown, estimate,
    mode, picofarads,
};
use super::{lines, names};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct I2c21;

static META: CheckMeta = CheckMeta {
    id: "I2C-21",
    category: "I2C",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values],
    overlaps: &[],
    params: &[
        BUS_SPEED,
        PIN_CAPACITANCE,
        TRACE_CAPACITANCE,
        CABLE_CAPACITANCE,
    ],
};

impl Check for I2c21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Direct segments (buses joined by ties) with a line whose estimated capacitance is over the limit of the bus
    /// mode
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let i2c = cx.i2c();
        let mode = mode(cx, &META);
        let max = mode.capacitance_max;
        let mut out = Vec::new();
        for segment in &i2c.direct_segments {
            let c = estimate(cx, &META, segment);
            let over: Vec<_> = [("SCL", &c.scl), ("SDA", &c.sda)]
                .into_iter()
                .filter(|(_, line)| line.total() > max)
                .collect();
            if over.is_empty() {
                continue;
            }
            let shown: Vec<String> = over
                .iter()
                .map(|(name, line)| format!("{} on {name}", picofarads(line.total())))
                .collect();
            let mut f = cx
                .finding(&META)
                .nets(segment.iter().flat_map(|i| lines(&i2c.buses[*i])))
                .message(format!(
                    "I2C bus {}: an estimated {}, over the {} allowed at {}",
                    names(cx, segment),
                    shown.join(" and "),
                    picofarads(max),
                    mode.speed
                ));
            for (name, line) in &over {
                f = f.related_parts(line.capacitors.iter().copied()).fact(
                    format!("{name} capacitance"),
                    breakdown(cx, line),
                    assumed(),
                );
            }
            out.push(
                f.fact(
                    BUS_SPEED.name,
                    mode.speed,
                    cx.param_source(&META, BUS_SPEED.name),
                )
                .fix("split the bus with a buffer (TI SCPA054), put fewer devices on it, shorten it, or remove capacitors from the lines")
                .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&I2c21));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};
    use crate::{Confidence, RunOptions};

    #[test]
    fn over_the_limit() {
        // /I2C1 has 470 pF capacitors on its lines, /I2C3 three devices and the project's 380 pF cable; /I2C2 has
        // 100 pF capacitors, /I2C4 one device and the cable
        let case = "i2c-21_bus_capacitance";
        assert_eq!(
            fingerprints(&super::I2c21, case),
            ["I2C-21:net /SCL1|net /SDA1", "I2C-21:net /SCL3|net /SDA3"]
        );
        let report = report_with(&super::I2c21, case, &with_project(case));
        assert!(
            report
                .findings
                .iter()
                .all(|f| f.confidence == Confidence::Estimate)
        );
        assert_eq!(
            fingerprints_with(&super::I2c21, case, &RunOptions::default()),
            ["I2C-21:net /SCL1|net /SDA1"],
            "no cable without the project file"
        );
    }

    #[test]
    fn fast_mode_plus_allows_550_pf() {
        // /I2C1 is at 490 pF
        let mut opts = RunOptions::default();
        opts.config.set_text("i2c.bus_speed", "1M").unwrap();
        let case = "i2c-21_bus_capacitance";
        assert!(fingerprints_with(&super::I2c21, case, &opts).is_empty());
    }
}
