//! The built-in internals: connector pinouts and dev-board modules, one TOML file each in `erc_checks/internals/`,
//! compiled in. Each file cites the vendor document or standard it was checked against.

use super::def::InternalsDef;
use std::collections::BTreeMap;
use std::sync::OnceLock;

macro_rules! builtins {
    ($($name:literal),* $(,)?) => {
        /// Every built-in by name, with its file's text
        pub const FILES: &[(&str, &str)] = &[
            $(($name, include_str!(concat!("../../internals/", $name, ".toml")))),*
        ];
    };
}

builtins!(
    "arduino-nano",
    "blackpill-f411",
    "bluepill",
    "displayport",
    "esp32-c3-devkitc",
    "esp32-devkitc",
    "esp32-s3-devkitc",
    "feather",
    "ftdi-uart-6",
    "jtag-20",
    "lipo-jst-ph-2",
    "mikrobus",
    "nucleo-32",
    "pc-fan-2pin",
    "pc-fan-3pin",
    "pc-fan-4pin",
    "pmod-12",
    "qwiic",
    "rpi-pico",
    "rpi-pico-w",
    "sata-data",
    "servo-3pin",
    "swd-10",
    "tc2030",
    "teensy-40",
    "usb-a",
    "usb-c",
    "usb-micro-b",
);

/// The built-ins, read once
fn all() -> &'static BTreeMap<&'static str, InternalsDef> {
    static ALL: OnceLock<BTreeMap<&'static str, InternalsDef>> = OnceLock::new();
    ALL.get_or_init(|| {
        FILES
            .iter()
            .map(|(name, text)| {
                let def = InternalsDef::parse(text)
                    .expect("every built-in parses (internals::tests::builtins_parse)");
                (*name, def)
            })
            .collect()
    })
}

/// A built-in by name
pub fn get(name: &str) -> Option<&'static InternalsDef> {
    all().get(name)
}

/// The names of the built-ins, sorted
pub fn names() -> impl Iterator<Item = &'static str> {
    all().keys().copied()
}
