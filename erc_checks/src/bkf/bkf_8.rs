//! `BKF-8` I2C device on a rail that can be off

use crate::i2c::offbus_devices::off_devices;
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Bkf8;

static META: CheckMeta = CheckMeta {
    id: "BKF-8",
    category: "BKF",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PowerStates,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Bkf8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The devices on a rail that can be off while the pull-ups of their bus are on, where no part data tells what
    /// their bus pins do without a supply: an estimate. `I2C-11` has those whose data tells.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        off_devices(cx)
            .iter()
            .filter(|group| !group.certain())
            .map(|group| {
                group
                    .finding(cx, &META)
                    .fix("check the datasheet's limit on SCL and SDA at VDD = 0 V; without fail-safe pins, an always-on rail, or a bus switch that opens with the rail")
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Bkf8));

#[cfg(test)]
mod tests {
    #[test]
    fn device_without_data() {
        // U4 (a sensor without part data) on /A_SCL, off while the controller runs. Right: U5 on the rail of its
        // pull-ups, U6 always on
        let found = crate::testing::fingerprints(&super::Bkf8, "bkf-8_device_off_on_live_bus");
        assert_eq!(
            found,
            ["BKF-8:net +3V3_SENS|net /A_SCL|net /A_SDA"],
            "{found:?}"
        );
    }
}
