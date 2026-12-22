//! `PIN-8` TVS standoff voltage below the input's operating maximum

use super::pin_8_standoff::{
    BREAKDOWN_RATIO, ClampKind, RailRange, inputs, judge, placed, rail_range, rating,
};
use crate::component::{SAME_REL, fitted_sorted};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Pin8;

static META: CheckMeta = CheckMeta {
    id: "PIN-8",
    category: "PIN",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "usb_vbus_max",
            default: 5.5,
            unit: "V",
            doc: "the highest VBUS voltage of a USB input whose net has no voltage in the project file",
            choices: &[],
        },
        BREAKDOWN_RATIO,
    ],
};

/// The voltage a USB input's net name states when it says no more than that it is VBUS
const USB_VBUS_NOMINAL: f64 = 5.0;

impl Check for Pin8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted TVS from a power input (or a rail it reaches through a fuse, ferrite, diode or FET) to ground:
    /// its standoff voltage against the highest voltage of that net. TVSs on other rails are `SHORT-10`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let inputs = inputs(cx);
        let mut out = Vec::new();
        for p in fitted_sorted(cx) {
            let Some(rated) = rating(cx, p).filter(|r| r.kind == ClampKind::Tvs) else {
                continue;
            };
            let Some(at) = placed(cx, p) else { continue };
            let Some(usb) = inputs.get(&at.rail) else {
                continue;
            };
            let named = rail_range(cx, at.rail);
            let plain_vbus = named.as_ref().is_none_or(|r| {
                !r.stated() && (r.max - USB_VBUS_NOMINAL).abs() <= SAME_REL * USB_VBUS_NOMINAL
            });
            let range = if *usb && plain_vbus {
                RailRange {
                    min: 0.0,
                    max: cx.param(&META, "usb_vbus_max"),
                    source: cx.param_source(&META, "usb_vbus_max"),
                }
            } else {
                let Some(r) = named else { continue };
                r
            };
            out.extend(judge(
                cx,
                &META,
                p,
                &rated,
                &at,
                &range,
                "a TVS whose standoff voltage is at or above the highest normal input (15 V or 16 V on 12 V automotive, 6 V on USB VBUS), then check its clamping voltage (PIN-9)",
            ));
        }
        out
    }
}

inventory::submit!(Registered(&Pin8));

#[cfg(test)]
mod tests {
    use super::Pin8;
    use crate::Severity;
    use crate::testing::{fingerprints, report_with, with_project};

    const SCH: &str = "pin-8_tvs_standoff";

    #[test]
    fn standoff_below_the_input() {
        let found = fingerprints(&Pin8, SCH);
        assert_eq!(
            found,
            [
                "PIN-8:net +12V_IN|part D1",
                "PIN-8:net +24V|part D5",
                "PIN-8:net +5V_USB|part D3",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn only_above_breakdown_is_an_error() {
        let r = report_with(&Pin8, SCH, &with_project(SCH));
        let severity = |part: &str| {
            r.findings
                .iter()
                .find(|f| f.fingerprint.ends_with(part))
                .map(|f| f.severity)
        };
        assert_eq!(severity("part D1"), Some(Severity::Error));
        assert_eq!(severity("part D3"), Some(Severity::Warning));
        assert_eq!(severity("part D5"), Some(Severity::Warning));
    }
}
