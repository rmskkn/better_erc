//! `I2C-5` I2C address collision

use super::i2c_address::{Addressed, address_fact, clashes, shown, with_values};
use super::{lines, names};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct I2c5;

static META: CheckMeta = CheckMeta {
    id: "I2C-5",
    category: "I2C",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for I2c5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts of one bus, with what ties and always-on translators join to it, that answer at the same address. A
    /// part whose strap pins the design does not settle is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let i2c = cx.i2c();
        let addressed = Addressed::of(cx);
        let mut out = Vec::new();
        for buses in &addressed.joined {
            for clash in clashes(&addressed.on(cx, buses)) {
                let mut f = cx
                    .finding(&META)
                    .parts(clash.parts())
                    .related_nets(buses.iter().flat_map(|i| lines(&i2c.buses[*i])))
                    .message(format!(
                        "{} answer at the same address {} on I2C bus {}",
                        with_values(cx, clash.parts()),
                        shown(&clash.addresses),
                        names(cx, buses)
                    ));
                if clash.is_by_shared_address() {
                    f = f.severity(Severity::Warning).fix(
                        "another strap setting, or firmware that turns the shared address off before it uses the other part",
                    );
                } else {
                    f = f.fix("another strap setting, a part with another address, a multiplexer or a second bus");
                }
                for device in &clash.devices {
                    f = address_fact(f, cx, device);
                }
                out.push(f.build());
            }
        }
        out
    }
}

inventory::submit!(Registered(&I2c5));

#[cfg(test)]
mod tests {
    use crate::meta::Severity;
    use crate::testing::{fingerprints, report_with, with_project};

    #[test]
    fn collisions() {
        // U1 and U2 have the same straps, U3 is at the next address and U4's strap goes to a controller. U5 and U6
        // sit on both sides of a translator that is always on. U8 is at U7's group address.
        let case = "i2c-5_address_collision";
        let found = fingerprints(&super::I2c5, case);
        assert_eq!(
            found,
            [
                "I2C-5:part U1|part U2",
                "I2C-5:part U5|part U6",
                "I2C-5:part U7|part U8"
            ],
            "{found:?}"
        );
        let report = report_with(&super::I2c5, case, &with_project(case));
        let warnings: Vec<&str> = report
            .findings
            .iter()
            .filter(|f| f.severity == Severity::Warning)
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(warnings, ["I2C-5:part U7|part U8"]);
    }
}
