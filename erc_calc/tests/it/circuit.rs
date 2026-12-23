//! What every calculation reads from a circuit, its inputs, and the list of calculations

use erc_analysis::calc::bias::Bias;
use erc_calc::test_support::{Bench, Pin, close, run};
use erc_calc::{FindError, Given, InputError, Inputs, Spread, Unit, calculation, calculations};
use erc_model::Provenance;
use erc_model::passive::PassiveParam;

fn ends(spread: Spread) -> [f64; 3] {
    [spread.low, spread.nominal, spread.high]
}

#[test]
fn a_value_has_its_tolerance_and_both_sources() {
    let bench = Bench::new()
        .resistor("R1", "10k", ["/A", "/B"])
        .field("R1", "Tolerance", "1%")
        .resistor("R2", "10k", ["/A", "/B"])
        .capacitor("C1", "100n", ["/A", "/B"])
        .resistor("R3", "DNP?", ["/A", "/B"])
        .build();
    let cx = bench.circuit();
    let value = |name| cx.main_value(cx.find_part(name).unwrap());

    let stated = value("R1").unwrap();
    close(ends(stated.spread), [9900.0, 10e3, 10100.0]);
    assert_eq!(stated.inputs[1].name, "R1 tolerance");
    assert!(!stated.inputs[1].source.is_estimate());

    let assumed = value("R2").unwrap();
    close(ends(assumed.spread), [9500.0, 10e3, 10500.0]);
    assert!(matches!(
        assumed.inputs[1].source,
        Provenance::Assumed { .. }
    ));

    let capacitor = value("C1").unwrap();
    assert_eq!(capacitor.unit, Unit::Farad);
    close(ends(capacitor.spread), [80e-9, 100e-9, 120e-9]);

    let missing = value("R3").unwrap_err();
    assert!(missing.0.contains("R3"), "{missing}");
}

#[test]
fn a_net_has_its_voltage_or_the_reason_why_not() {
    let bench = Bench::new()
        .resistor("R1", "10k", ["+3V3", "/A"])
        .resistor("R2", "10k", ["/A", "GND"])
        .volts("/HV", 400.0)
        .build();
    let cx = bench.circuit();
    let volts = |name| cx.volts(cx.find_net(name).unwrap());
    close(ends(volts("+3V3").unwrap().spread), [3.3; 3]);
    close(ends(volts("GND").unwrap().spread), [0.0; 3]);
    let stated = volts("/HV").unwrap();
    close(ends(stated.spread), [400.0; 3]);
    assert!(matches!(
        stated.inputs[0].source,
        Provenance::ProjectFile { .. }
    ));
    assert!(volts("/A").unwrap_err().0.contains("/A"));
}

#[test]
fn a_rail_that_is_off_has_no_voltage() {
    let bench = Bench::new()
        .part(
            "J1",
            "Connector:Conn_01x02",
            "12V in",
            &[
                Pin::passive("1", "Pin_1", "+12V"),
                Pin::passive("2", "Pin_2", "GND"),
            ],
        )
        .part(
            "U1",
            "Regulator_Linear:AMS1117-3.3",
            "AMS1117-3.3",
            &[
                Pin::power("1", "GND", "GND"),
                Pin::power_out("2", "VO", "+3V3"),
                Pin::power("3", "VI", "+12V"),
            ],
        )
        .part(
            "J2",
            "Connector:Conn_01x02",
            "3V3 in",
            &[
                Pin::passive("1", "Pin_1", "+3V3"),
                Pin::passive("2", "Pin_2", "GND"),
            ],
        )
        .build();
    let on = bench.circuit();
    let net = on.find_net("+12V").unwrap();
    assert!(on.volts(net).is_ok());
    let off = bench
        .states()
        .into_iter()
        .map(|name| bench.circuit_in(name))
        .find(|cx| cx.state.is_some_and(|s| s.is_off(net)));
    let off = off.unwrap_or_else(|| panic!("+12V is off in no state of {:?}", bench.states()));
    assert!(off.volts(net).unwrap_err().0.contains("no supply"));
    assert!(run(&off, "divider", &[]).entries.is_empty());
}

#[test]
fn a_rating_comes_from_a_field_or_is_unknown() {
    let bench = Bench::new()
        .resistor("R1", "10k", ["/A", "/B"])
        .field("R1", "Power", "0.1W")
        .build();
    let cx = bench.circuit();
    let part = cx.find_part("r1").unwrap();
    let power = cx.param(part, PassiveParam::Power, Unit::Watt, f64::min);
    close(ends(power.unwrap().spread), [0.1; 3]);
    let volts = cx.param(part, PassiveParam::WorkingVoltage, Unit::Volt, f64::min);
    assert!(volts.unwrap_err().0.contains("R1"));
}

#[test]
fn names_find_parts_and_nets() {
    let bench = Bench::new()
        .resistor("R1", "10k", ["/MCU/ADC", "/PSU/EN"])
        .resistor("R2", "10k", ["/MCU/EN", "GND"])
        .build();
    let cx = bench.circuit();
    let net = |text| cx.find_net(text).map(|n| cx.net_name(n));
    assert_eq!(net("/MCU/ADC"), Ok("/MCU/ADC"));
    assert_eq!(net("adc"), Ok("/MCU/ADC"));
    assert!(matches!(net("EN"), Err(FindError::Several { names, .. }) if names.len() == 2));
    assert!(matches!(net("X"), Err(FindError::NotFound { .. })));
}

#[test]
fn inputs_are_read_by_their_kind() {
    let bench = Bench::new().resistor("R1", "10k", ["/A", "GND"]).build();
    let cx = bench.circuit();
    let read = |name: &str, key: &str, text: &str| {
        let given = Given::from([(key.to_owned(), text.to_owned())]);
        Inputs::read(calculation(name).unwrap().inputs, &given, &cx)
    };
    let from = read("resistance", "from", "/A").unwrap();
    assert_eq!(from.net("from"), cx.find_net("/A").ok());
    assert_eq!(from.net("to"), None);
    let top = |text| read("divider", "top", text).map(|i| i.known("top", "Top").map(|k| k.spread));
    assert_eq!(top("1.2kV"), Ok(Some(Spread::exact(1200.0))));
    assert_eq!(top("-12"), Ok(Some(Spread::exact(-12.0))));
    assert_eq!(top(" "), Ok(None));
    assert!(matches!(top("10kΩ"), Err(InputError::NotInRange { .. })));
    assert!(matches!(top("1e9"), Err(InputError::NotInRange { .. })));
    assert!(matches!(
        read("resistance", "from", "/X"),
        Err(InputError::NotFound { .. })
    ));
    assert!(matches!(
        read("divider", "from", "/A"),
        Err(InputError::NoSuchInput { .. })
    ));
}

#[test]
fn every_calculation_is_named_once_and_described() {
    let mut names: Vec<&str> = calculations().iter().map(|c| c.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), calculations().len());
    for calc in calculations() {
        assert!(
            calc.summary.ends_with('.') && !calc.features.is_empty(),
            "{calc:?}"
        );
        assert!(
            calc.inputs.iter().all(|i| i.help.ends_with('.')),
            "{calc:?}"
        );
    }
}

/// A capacitor that may be bought as either of two order codes, each with a bias curve of its own
#[test]
fn every_order_code_has_its_bias_curve() {
    let data = r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-STRONG"
match = ["BENCH-STRONG"]

[part.bias]
left = [[0, 1.0], [10, 0.8]]
doc = "TEST p. 1"

[[part]]
name = "BENCH-WEAK"
match = ["BENCH-WEAK"]

[part.bias]
left = [[0, 1.0], [10, 0.4]]
doc = "TEST p. 2"
"#;
    let bench = Bench::new()
        .capacitor("C1", "10u", ["+5V", "GND"])
        .field("C1", "MPN", "BENCH-STRONG")
        .field("C1", "MPN2", "BENCH-WEAK")
        .part_file("bench.toml", data)
        .build();
    let cx = bench.circuit();
    let bias = Bias::of(cx.view, cx.tech, cx.part_files);
    let left = bias.left(cx.find_part("C1").unwrap(), 5.0).unwrap();
    assert_eq!(left.mpn.as_deref(), Some("BENCH-WEAK"), "the least counts");
    // Half way from 1.0 to 0.4
    close([left.farads], [7e-6]);
    assert!(left.exact, "{left:?}");
}
