//! What a voltage on a pin does while the pin's part has no supply. Shared by the checks on supplies that can be off
//! (`BKF`, `I2C-11`, `LEAK-2`).
//!
//! A CMOS pin has a clamp diode to its supply, unless it is made to do without: a voltage on the pin then feeds the
//! supply that is off. The part data says which it is. A limit against the supply (VCC + 0.3 V) belongs to a pin with
//! the diode, a limit in volts to one without (SZZA036 section 4.4.2).

use crate::Ctx;
use crate::lvl::level_links;
use erc_analysis::interface::can_line;
use erc_analysis::names::{Signal, interface_signals};
use erc_analysis::pins::PinUse;
use erc_model::class::LogicFamily;
use erc_model::part_data::Level;
use erc_model::{Fact, NetId, PartClass, PinId, Provenance};

/// The forward voltage of a clamp diode, volts (SZZA036 section 4.6.20: "at least 0.7 V")
pub(crate) const CLAMP_DROP: f64 = 0.7;

/// What a pin does with a voltage while its part has no supply
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unpowered {
    /// It takes the voltage and passes no current on
    Stands,
    /// It passes the current to the part's supply
    Clamps,
}

/// What `pin` does with `volts` on it while its part has no supply. `None` for a pin that is no signal pin, and where
/// neither the part data nor the kind of the part tells.
///
/// Without data, a digital pin of an MCU, SoC, FPGA, memory, generic IC or HC, HCT, AC or ACT logic part is assumed to
/// have the clamp diode, so a finding that carries the fact is an estimate. Other parts are too varied to assume.
pub(crate) fn unpowered(cx: &Ctx, pin: PinId, volts: f64) -> Option<Fact<Unpowered>> {
    let class = cx.classes().get(cx.board().pin(pin).part);
    let what = cx.pins().what(pin);
    if !class.is_ic() || !is_signal(what) {
        return None;
    }
    let model = cx.pins().get(pin)?;
    let answer = |stands: bool| {
        if stands {
            Unpowered::Stands
        } else {
            Unpowered::Clamps
        }
    };
    if let Some(safe) = &model.fail_safe {
        return Some(safe.clone().map(answer));
    }
    if let Some(limit) = &model.abs_max {
        // The channel of an analog switch reaches the supply through its transistors, whatever its limit
        let own_limit = matches!(limit.value, Level::Volts(_));
        if !(own_limit && what == Some(PinUse::Channel)) {
            return limit
                .value
                .volts(Some(0.0))
                .map(|highest| limit.clone().map(|_| answer(volts <= highest)));
        }
        return None;
    }
    assumed_clamp(cx, pin, class, what).then(|| {
        Fact::new(
            Unpowered::Clamps,
            Provenance::Assumed {
                rule: "a CMOS pin has a clamp diode to its supply".to_owned(),
            },
        )
    })
}

/// The supply that the clamp diode of `pin` leads to: the one its levels refer to
pub(crate) fn supply(cx: &Ctx, pin: PinId) -> Option<Fact<NetId>> {
    if let Some(stated) = cx.pins().get(pin)?.supply.as_ref() {
        return Some(stated.clone());
    }
    level_links::rail(cx, pin).map(|rail| Fact::new(rail.net, rail.source))
}

/// The current that `volts` behind `ohms` pushes through one diode into a rail at 0 V, amperes: the worst case, before
/// the rail rises. Infinite without a resistance, 0 below the diode's forward voltage.
pub(crate) fn diode_current(volts: f64, ohms: f64) -> f64 {
    let over = volts - CLAMP_DROP;
    if over <= 0.0 { 0.0 } else { over / ohms }
}

/// A use with a signal on it, as opposed to power, a setting or a node of the part's own circuit
pub(crate) fn is_signal(what: Option<PinUse>) -> bool {
    match what {
        None => true,
        Some(what) => matches!(
            what,
            PinUse::Data
                | PinUse::Gpio
                | PinUse::Enable { .. }
                | PinUse::OutputEnable { .. }
                | PinUse::Reset { .. }
                | PinUse::ChipSelect { .. }
                | PinUse::WriteProtect { .. }
                | PinUse::Hold { .. }
                | PinUse::Standby { .. }
                | PinUse::PowerGood
                | PinUse::Interrupt
                | PinUse::Strap
                | PinUse::Address
                | PinUse::Mode
                | PinUse::Direction
                | PinUse::ClockIn
                | PinUse::ClockOut
                | PinUse::AnalogInput
                | PinUse::AnalogOutput
                | PinUse::Channel
        ),
    }
}

/// Whether a pin without data is one that has a clamp diode as a rule: a digital pin with a drive, of a CMOS part.
/// Open-drain flags and the lines of USB and CAN are left out: they are often made to take a voltage.
fn assumed_clamp(cx: &Ctx, pin: PinId, class: PartClass, what: Option<PinUse>) -> bool {
    let cmos = class.is_programmable()
        || matches!(
            class,
            PartClass::Memory { .. }
                | PartClass::Ic
                | PartClass::Logic {
                    family: Some(
                        LogicFamily::Hc | LogicFamily::Hct | LogicFamily::Ac | LogicFamily::Act
                    )
                }
        );
    let other = matches!(
        what,
        Some(
            PinUse::PowerGood
                | PinUse::Interrupt
                | PinUse::AnalogInput
                | PinUse::AnalogOutput
                | PinUse::Channel
        )
    );
    let name = cx.board().pin(pin).name.as_str();
    let bus = can_line(name).is_some()
        || interface_signals([name])
            .iter()
            .any(|s| matches!(s, Signal::UsbDp | Signal::UsbDm));
    cmos && !other && !bus && cx.pins().drive(pin).is_some()
}
