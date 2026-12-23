//! Leakage of a capacitor: the most that its maker allows at the voltage and temperature it works at.
//!
//! The figures come from the part's own series or part file. An electrolytic states a current at its rated voltage, or
//! a share of C·V with a floor, and often how many times that it may leak when hot. A ceramic states an insulation
//! resistance. A capacitor without such a figure has no answer, and neither its technology nor its value gives one.

use crate::passive_tech::{Passive, Stated};
use crate::value::format_si;
use erc_model::passive::PassiveParam;
use erc_model::{Provenance, Unit};

/// The temperature the makers state leakage at, °C
const ROOM_CELSIUS: f64 = 25.0;

/// The most a capacitor leaks, for one of its order codes
#[derive(Clone, Debug, PartialEq)]
pub struct Leakage {
    /// A
    pub amps: f64,
    /// The field that names the order code (`Mpn2`); `None` for a part without order codes
    pub mpn: Option<String>,
    /// How it was found (`0.1·C·V for 4.7 µF at 3.3 V, 10 times that at 85 °C`)
    pub how: String,
    /// The document of the maker's figure
    pub source: Provenance,
}

/// The most a capacitor leaks with `volts` across it at `celsius`, for each of its order codes in field order; `None`
/// for one whose maker's figure is not known. `farads` stands in for a value that no source of the part states.
///
/// Where the maker gives no figure for a hot part, that of room temperature stands: the part leaks at least as much.
pub fn each(
    passive: &Passive,
    farads: Option<f64>,
    volts: f64,
    celsius: f64,
) -> Vec<Option<Leakage>> {
    let codes = passive.mpns.len().max(1);
    (0..codes)
        .map(|code| {
            let one = OrderCode { passive, code };
            let mut found = one.at_room(farads, volts.abs())?;
            let times = times_hot(&one.hot_points(), celsius);
            if times > 1.0 {
                found.amps *= times;
                found.how = format!("{}, {times:.1} times that at {celsius} °C", found.how);
            }
            Some(found)
        })
        .collect()
}

/// The order code that leaks the most; `None` when no maker's figure is known
pub fn worst(passive: &Passive, farads: Option<f64>, volts: f64, celsius: f64) -> Option<Leakage> {
    each(passive, farads, volts, celsius)
        .into_iter()
        .flatten()
        .max_by(|a, b| a.amps.total_cmp(&b.amps))
}

/// How many times the leakage at room temperature a part leaks at `celsius`: between two of the maker's points along
/// an exponential, above the last one that one's
fn times_hot(points: &[(f64, f64)], celsius: f64) -> f64 {
    let mut below = (ROOM_CELSIUS, 1.0);
    for &(at, times) in points {
        if celsius <= at {
            let share = ((celsius - below.0) / (at - below.0)).max(0.0);
            return below.1 * f64::powf(times / below.1, share);
        }
        below = (at, times);
    }
    below.1
}

/// One order code of a passive, by its place among the fields
struct OrderCode<'p> {
    passive: &'p Passive,
    code: usize,
}

impl<'p> OrderCode<'p> {
    fn stated(&self, param: PassiveParam) -> Option<(f64, &'p Stated)> {
        let stated = self.passive.each(param).get(self.code).copied().flatten()?;
        Some((stated.value().number()?, stated))
    }

    fn number(&self, param: PassiveParam) -> Option<f64> {
        self.stated(param).map(|(number, _)| number)
    }

    /// The maker's points above room temperature, the coolest first
    fn hot_points(&self) -> Vec<(f64, f64)> {
        [
            (85.0, PassiveParam::LeakageX85),
            (105.0, PassiveParam::LeakageX105),
            (125.0, PassiveParam::LeakageX125),
        ]
        .into_iter()
        .filter_map(|(celsius, param)| Some((celsius, self.number(param)?)))
        .collect()
    }

    fn at_room(&self, farads: Option<f64>, volts: f64) -> Option<Leakage> {
        let farads = self.number(PassiveParam::Capacitance).or(farads);
        let at = format_si(volts, Unit::Volt);
        let found = |amps: f64, how: String, stated: &Stated| Leakage {
            amps,
            mpn: self.passive.mpns.get(self.code).cloned(),
            how,
            source: stated.fact.source.clone(),
        };
        if let Some((amps, stated)) = self.stated(PassiveParam::Leakage) {
            // Taken in proportion to the voltage: less than the maker's figure below the rated one
            let share = self
                .number(PassiveParam::RatedVoltage)
                .filter(|rated| *rated > 0.0)
                .map_or(1.0, |rated| (volts / rated).min(1.0));
            let how = format!(
                "{} at the rated voltage, taken at {at}",
                format_si(amps, Unit::Ampere)
            );
            return Some(found(amps * share, how, stated));
        }
        if let Some((share, stated)) = self.stated(PassiveParam::LeakageCv) {
            let farads = farads?;
            let by_value = share * farads * volts;
            let floor = self.number(PassiveParam::LeakageFloor).unwrap_or(0.0);
            let how = if by_value >= floor {
                format!("{share}·C·V for {} at {at}", format_si(farads, Unit::Farad))
            } else {
                format!(
                    "the maker's lowest limit, {}",
                    format_si(floor, Unit::Ampere)
                )
            };
            return Some(found(by_value.max(floor), how, stated));
        }
        let flat = self.stated(PassiveParam::Insulation);
        let by_value = self
            .stated(PassiveParam::InsulationRc)
            .zip(farads.filter(|f| *f > 0.0))
            .map(|((seconds, stated), farads)| (seconds / farads, stated));
        let (ohms, stated) = [flat, by_value]
            .into_iter()
            .flatten()
            .filter(|(ohms, _)| *ohms > 0.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let how = format!(
            "{} of insulation resistance at {at}",
            format_si(ohms, Unit::Ohm)
        );
        Some(found(volts / ohms, how, stated))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::passive_tech::{PassiveKind, TechSource};
    use erc_model::Fact;
    use erc_model::passive::PassiveValue;

    /// A capacitor with these parameters, by the field of the order code that states them
    fn capacitor(mpns: &[&str], stated: &[(&str, PassiveParam, f64)]) -> Passive {
        let stated = stated.iter().map(|(mpn, param, number)| Stated {
            param: *param,
            from: TechSource::OrderCode,
            mpn: Some((*mpn).to_owned()),
            fact: Fact::new(
                PassiveValue::Number(*number),
                Provenance::Datasheet {
                    doc: "EX p. 1".to_owned(),
                },
            ),
        });
        let mpns = mpns.iter().map(|m| (*m).to_owned()).collect();
        Passive::new(PassiveKind::Capacitor, mpns, stated.collect())
    }

    #[test]
    fn the_makers_formulas() {
        use PassiveParam::{Capacitance, Insulation, InsulationRc, LeakageCv, LeakageFloor};
        use PassiveParam::{LeakageX85, RatedVoltage};
        let amps = |stated: &[(&str, PassiveParam, f64)], volts: f64, celsius: f64| {
            let stated: Vec<_> = [&[("Mpn1", Capacitance, 10e-6)][..], stated].concat();
            worst(&capacitor(&["Mpn1"], &stated), None, volts, celsius).map(|l| l.amps)
        };
        let near = |found: Option<f64>, want: f64| {
            let found = found.unwrap();
            assert!((found / want - 1.0).abs() < 1e-9, "{found} for {want}");
        };
        // 0.1·C·V, ten times that at 85 °C
        let polymer = [("Mpn1", LeakageCv, 0.1), ("Mpn1", LeakageX85, 10.0)];
        near(amps(&polymer, 3.3, 25.0), 3.3e-6);
        near(amps(&polymer, 3.3, 85.0), 33e-6);
        // The floor stands at a low voltage
        let wet = [("Mpn1", LeakageCv, 0.01), ("Mpn1", LeakageFloor, 3e-6)];
        near(amps(&wet, 0.6, 85.0), 3e-6);
        // 100 Ω·F of 10 µF are 10 MΩ, less than 10 GΩ
        let ceramic = [("Mpn1", Insulation, 10e9), ("Mpn1", InsulationRc, 100.0)];
        near(amps(&ceramic, 5.0, 25.0), 0.5e-6);
        // One number at the rated voltage
        let supercap = [
            ("Mpn1", PassiveParam::Leakage, 3e-6),
            ("Mpn1", RatedVoltage, 5.0),
        ];
        near(amps(&supercap, 2.5, 25.0), 1.5e-6);
        assert_eq!(amps(&[], 5.0, 25.0), None);
    }

    #[test]
    fn each_order_code_by_itself() {
        let two = capacitor(
            &["Mpn1", "Mpn2"],
            &[
                ("Mpn1", PassiveParam::Leakage, 1e-6),
                ("Mpn2", PassiveParam::Leakage, 5e-6),
            ],
        );
        let worst = worst(&two, None, 5.0, 25.0).unwrap();
        assert_eq!((worst.mpn.as_deref(), worst.amps), (Some("Mpn2"), 5e-6));
        let one = capacitor(&["Mpn1", "Mpn2"], &[("Mpn1", PassiveParam::Leakage, 1e-6)]);
        assert_eq!(each(&one, None, 5.0, 25.0)[1], None);
    }

    #[test]
    fn hot_parts() {
        let points = [(85.0, 10.0), (125.0, 12.0)];
        assert_eq!(times_hot(&points, 20.0), 1.0);
        assert!((times_hot(&points, 55.0) - 10_f64.sqrt()).abs() < 1e-9);
        assert_eq!(times_hot(&points, 85.0), 10.0);
        assert_eq!(times_hot(&points, 150.0), 12.0);
        assert_eq!(times_hot(&[], 85.0), 1.0);
    }
}
