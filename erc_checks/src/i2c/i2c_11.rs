//! `I2C-11` I2C device that loses its supply while the bus is on, without fail-safe inputs

use super::offbus_devices::off_devices;
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct I2c11;

static META: CheckMeta = CheckMeta {
    id: "I2C-11",
    category: "I2C",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PowerStates,
        Need::PartDb,
    ],
    overlaps: &["BKF-8"],
    params: &[],
};

impl Check for I2c11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The devices on a rail that can be off while the pull-ups of their bus are on, where the data of a part says
    /// that a bus pin does not stand the bus voltage without a supply. `BKF-8` has those without data.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        off_devices(cx)
            .iter()
            .filter(|group| group.certain())
            .map(|group| {
                group
                    .finding(cx, &META)
                    .fix("keep the devices powered, or put them behind a bus switch that opens with their rail, with pull-ups of their own from it")
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&I2c11));

#[cfg(test)]
mod tests {
    #[test]
    fn device_without_fail_safe_inputs() {
        // U4 (INA226, SCL limited to its supply) on /A_SCL, off while the controller runs. Right: U5 (TCA6408A, 6.5 V
        // whatever its supply) beside it, U6 on the rail of its pull-ups, U7 always on
        let found = crate::testing::fingerprints(&super::I2c11, "i2c-11_device_off_on_live_bus");
        assert_eq!(
            found,
            ["I2C-11:net +3V3_SENS|net /A_SCL|net /A_SDA"],
            "{found:?}"
        );
    }
}
