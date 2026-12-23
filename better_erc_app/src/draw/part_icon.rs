//! The icon of each type of part, drawn as its schematic symbol, its connector's face or a package with a mark. The
//! lines are in the theme's text colours, never in one that means a severity.

use better_erc::model::PartClass;
use better_erc::model::class::{
    BjtPolarity, Channel, ConnectorKind, DiodeKind, FuseKind, RegulatorKind, SwitchKind,
};
use egui::{Response, Sense, Ui, WidgetInfo, WidgetType, vec2};
use ve_theme::UiExt;
use ve_theme::icons::{IconImage, SvgIcon};

/// The side of an icon beside a line of text, points
const SIDE: f32 = 18.0;

macro_rules! icons {
    ($($name:ident = $file:literal;)*) => {
        $(static $name: SvgIcon = SvgIcon::new(
            concat!("part-", $file),
            include_str!(concat!("../../icons/parts/", $file, ".svg")),
        );)*

        #[cfg(test)]
        static ALL: &[&SvgIcon] = &[$(&$name),*];
    };
}

icons! {
    ANALOG_SWITCH = "analog-switch";
    BATTERY = "battery";
    CAPACITOR = "capacitor";
    CAPACITOR_POLARIZED = "capacitor-polarized";
    COMPARATOR = "comparator";
    CONNECTOR = "connector";
    CONNECTOR_BARREL = "connector-barrel";
    CONNECTOR_CARD = "connector-card";
    CONNECTOR_COAX = "connector-coax";
    CONNECTOR_FPC = "connector-fpc";
    CONNECTOR_HDMI = "connector-hdmi";
    CONNECTOR_HEADER = "connector-header";
    CONNECTOR_RJ45 = "connector-rj45";
    CONNECTOR_TERMINAL = "connector-terminal";
    CONNECTOR_USB_A = "connector-usb-a";
    CONNECTOR_USB_B = "connector-usb-b";
    CONNECTOR_USB_C = "connector-usb-c";
    CONNECTOR_USB_MICRO = "connector-usb-micro";
    CRYSTAL = "crystal";
    DIODE = "diode";
    DIODE_SCHOTTKY = "diode-schottky";
    DIODE_TVS = "diode-tvs";
    DIODE_ZENER = "diode-zener";
    FERRITE_BEAD = "ferrite-bead";
    FIDUCIAL = "fiducial";
    FPGA = "fpga";
    FUSE = "fuse";
    FUSE_RESETTABLE = "fuse-resettable";
    IC = "ic";
    INDUCTOR = "inductor";
    ISOLATOR = "isolator";
    JUMPER = "jumper";
    LED = "led";
    LOAD_SWITCH = "load-switch";
    LOGIC = "logic";
    MATED = "mated";
    MCU = "mcu";
    MEMORY = "memory";
    MOSFET = "mosfet";
    MOSFET_N = "mosfet-n";
    MOSFET_P = "mosfet-p";
    MOTOR = "motor";
    MOUNTING_HOLE = "mounting-hole";
    NET_TIE = "net-tie";
    OPAMP = "opamp";
    OSCILLATOR = "oscillator";
    REGULATOR = "regulator";
    REGULATOR_BOOST = "regulator-boost";
    REGULATOR_BUCK = "regulator-buck";
    REGULATOR_BUCK_BOOST = "regulator-buck-boost";
    REGULATOR_CHARGER = "regulator-charger";
    REGULATOR_LDO = "regulator-ldo";
    RELAY = "relay";
    RESISTOR = "resistor";
    SOC = "soc";
    SOLENOID = "solenoid";
    SOLID_STATE_RELAY = "solid-state-relay";
    SWITCH = "switch";
    SWITCH_DIP = "switch-dip";
    SWITCH_MOMENTARY = "switch-momentary";
    SWITCH_SLIDE = "switch-slide";
    TEST_POINT = "test-point";
    THERMISTOR = "thermistor";
    TRANSCEIVER = "transceiver";
    TRANSFORMER = "transformer";
    TRANSISTOR = "transistor";
    TRANSISTOR_NPN = "transistor-npn";
    TRANSISTOR_PNP = "transistor-pnp";
    TRANSLATOR = "translator";
    UNKNOWN = "unknown";
}

/// The icon of a part's type; a kind without one of its own has that of its type
pub fn part_icon(class: PartClass) -> &'static SvgIcon {
    match class {
        PartClass::Resistor => &RESISTOR,
        PartClass::Thermistor { .. } => &THERMISTOR,
        PartClass::Capacitor { polarized: false } => &CAPACITOR,
        PartClass::Capacitor { polarized: true } => &CAPACITOR_POLARIZED,
        PartClass::Inductor => &INDUCTOR,
        PartClass::FerriteBead => &FERRITE_BEAD,
        PartClass::Diode { kind } => diode(kind),
        PartClass::Bjt {
            polarity: Some(BjtPolarity::Npn),
        } => &TRANSISTOR_NPN,
        PartClass::Bjt {
            polarity: Some(BjtPolarity::Pnp),
        } => &TRANSISTOR_PNP,
        PartClass::Bjt { polarity: None } | PartClass::Transistor => &TRANSISTOR,
        PartClass::Mosfet {
            channel: Some(Channel::N),
        } => &MOSFET_N,
        PartClass::Mosfet {
            channel: Some(Channel::P),
        } => &MOSFET_P,
        PartClass::Mosfet { channel: None } => &MOSFET,
        PartClass::Connector { kind } => connector(kind),
        PartClass::TestPoint => &TEST_POINT,
        PartClass::Switch { kind } => match kind {
            Some(SwitchKind::Momentary) => &SWITCH_MOMENTARY,
            Some(SwitchKind::Slide) => &SWITCH_SLIDE,
            Some(SwitchKind::Dip) => &SWITCH_DIP,
            Some(SwitchKind::Toggle) | None => &SWITCH,
        },
        PartClass::Relay => &RELAY,
        PartClass::SolidStateRelay => &SOLID_STATE_RELAY,
        PartClass::Motor => &MOTOR,
        PartClass::Solenoid => &SOLENOID,
        PartClass::Crystal => &CRYSTAL,
        PartClass::Oscillator => &OSCILLATOR,
        PartClass::Regulator { kind } => match kind {
            Some(RegulatorKind::Ldo) => &REGULATOR_LDO,
            Some(RegulatorKind::Buck) => &REGULATOR_BUCK,
            Some(RegulatorKind::Boost) => &REGULATOR_BOOST,
            Some(RegulatorKind::BuckBoost) => &REGULATOR_BUCK_BOOST,
            Some(RegulatorKind::Charger) => &REGULATOR_CHARGER,
            None => &REGULATOR,
        },
        PartClass::LoadSwitch => &LOAD_SWITCH,
        PartClass::Translator { .. } => &TRANSLATOR,
        PartClass::Isolator => &ISOLATOR,
        PartClass::Mcu => &MCU,
        PartClass::Soc => &SOC,
        PartClass::Fpga => &FPGA,
        PartClass::Memory { .. } => &MEMORY,
        PartClass::Transceiver { .. } => &TRANSCEIVER,
        PartClass::Opamp => &OPAMP,
        PartClass::Comparator => &COMPARATOR,
        PartClass::AnalogSwitch => &ANALOG_SWITCH,
        PartClass::Logic { .. } => &LOGIC,
        PartClass::Fuse {
            kind: Some(FuseKind::Resettable),
        } => &FUSE_RESETTABLE,
        PartClass::Fuse { .. } => &FUSE,
        PartClass::Battery => &BATTERY,
        PartClass::Transformer => &TRANSFORMER,
        PartClass::NetTie => &NET_TIE,
        PartClass::Jumper => &JUMPER,
        PartClass::Mated => &MATED,
        PartClass::Fiducial => &FIDUCIAL,
        PartClass::MountingHole => &MOUNTING_HOLE,
        PartClass::Ic => &IC,
        PartClass::Unknown => &UNKNOWN,
    }
}

fn diode(kind: Option<DiodeKind>) -> &'static SvgIcon {
    match kind {
        Some(DiodeKind::Schottky) => &DIODE_SCHOTTKY,
        // One direction only conducts and breaks down as a Zener does
        Some(
            DiodeKind::Zener
            | DiodeKind::Tvs {
                bidirectional: Some(false),
            },
        ) => &DIODE_ZENER,
        Some(DiodeKind::Tvs { .. }) => &DIODE_TVS,
        Some(DiodeKind::Led) => &LED,
        Some(DiodeKind::Rectifier) | None => &DIODE,
    }
}

fn connector(kind: Option<ConnectorKind>) -> &'static SvgIcon {
    match kind {
        Some(ConnectorKind::UsbA) => &CONNECTOR_USB_A,
        Some(ConnectorKind::UsbB) => &CONNECTOR_USB_B,
        Some(ConnectorKind::UsbMicro) => &CONNECTOR_USB_MICRO,
        Some(ConnectorKind::UsbC) => &CONNECTOR_USB_C,
        Some(ConnectorKind::Hdmi | ConnectorKind::MicroHdmi) => &CONNECTOR_HDMI,
        Some(ConnectorKind::Rj45) => &CONNECTOR_RJ45,
        Some(ConnectorKind::Barrel) => &CONNECTOR_BARREL,
        Some(ConnectorKind::TerminalBlock) => &CONNECTOR_TERMINAL,
        Some(ConnectorKind::Card) => &CONNECTOR_CARD,
        Some(ConnectorKind::Fpc) => &CONNECTOR_FPC,
        Some(ConnectorKind::Coax) => &CONNECTOR_COAX,
        Some(ConnectorKind::Header) => &CONNECTOR_HEADER,
        None => &CONNECTOR,
    }
}

/// Draws the icon of a part's type, its name on hover
pub fn part_type(ui: &mut Ui, class: PartClass) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::hover());
    let icon = IconImage::new(part_icon(class)).size(SIDE);
    let tokens = ui.tokens();
    icon.paint(ui.painter(), &tokens, rect);
    let name = class.describe();
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, name.clone()));
    response.on_hover_text(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Every file has its line above, and every icon has its two tones and nothing in a severity's colour
    #[test]
    fn every_icon_file_is_in_use_and_in_style() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/icons/parts");
        let files: BTreeSet<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|f| {
                f.unwrap()
                    .path()
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        let named: BTreeSet<String> = ALL
            .iter()
            .map(|i| i.name.trim_start_matches("part-").to_owned())
            .collect();
        assert_eq!(files, named);
        for icon in ALL {
            assert!(icon.svg.contains(r#"viewBox="0 0 24 24""#), "{}", icon.name);
            for class in icon.svg.split("class=\"").skip(1) {
                let class = class.split('"').next().unwrap();
                let known = ["s-ink", "s-muted", "f-ink", "f-muted"];
                assert!(known.contains(&class), "{}: {class}", icon.name);
            }
        }
    }
}
