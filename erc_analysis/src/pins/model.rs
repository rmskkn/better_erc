//! Puts the sources of a pin's facts together.

use super::context::Context;
use super::grammar::{Reading, read};
use super::levels::{assume_cmos, from_data, pin_data};
use super::pin_text::{PinText, Same, same_pin};
use super::words::input_use;
use super::{Drive, Pin, PinUse};
use crate::class::{PartClass, PartClasses};
use crate::internal_pull::{PullDirection, internal_pull};
use crate::power::Power;
use erc_model::part_data::{Figure, InnerPull, McuPins, PartEntry, PullSide};
use erc_model::{
    EcadPinType, Fact, NetId, Part, PartId, PinDef, PinId, PinInst, Provenance, Pull, RoleKind,
    View,
};
use std::collections::{BTreeMap, BTreeSet};

/// What the facts of a board's pins are read from
pub struct Sources<'a> {
    pub view: View<'a>,
    pub classes: &'a PartClasses,
    pub power: &'a Power,
    pub data: &'a BTreeMap<PartId, PartEntry>,
    pub mcu: &'a McuPins,
}

impl<'a> Sources<'a> {
    pub fn part_pins(&self, id: PartId) -> Vec<(PinId, Pin)> {
        let board = self.view.board;
        let part = board.part(id);
        let class = self.classes.get(id);
        let definitions = self.definitions(part);
        let texts: Vec<PinText> = part
            .pins
            .iter()
            .map(|p| {
                let pin = board.pin(*p);
                PinText {
                    name: &pin.name,
                    etype: pin.etype.get().copied(),
                    inverted: definitions
                        .get(pin.number.as_str())
                        .is_some_and(|d| matches!(d.style.as_str(), "inverted" | "input_low")),
                }
            })
            .collect();
        let symbol = part.lib_id.rsplit(':').next().unwrap_or("");
        let context = Context::of(class, symbol, &texts);
        let mut pins: Vec<(PinId, Pin)> = part
            .pins
            .iter()
            .zip(&texts)
            .map(|(p, text)| {
                let definition = definitions.get(board.pin(*p).number.as_str()).copied();
                (*p, self.used(*p, text, definition, &context))
            })
            .collect();
        let part_text = format!("{symbol} {}", self.view.value_text(id).unwrap_or(""));
        let entry = self.data.get(&id);
        let only_supply = if class.is_ic() {
            self.only_supply(&pins)
        } else {
            None
        };
        for (p, pin) in &mut pins {
            let inst = board.pin(*p);
            if let Some(entry) = entry {
                let port = self.mcu.pins.get(p).map(|m| m.gpio.as_str());
                let names: Vec<&str> = std::iter::once(inst.name.as_str()).chain(port).collect();
                if let Some(data) = pin_data(entry, &names) {
                    from_data(pin, entry, data);
                    pin.supply = data
                        .supply
                        .as_ref()
                        .and_then(|name| self.supply_by_name(part, name))
                        .map(|net| {
                            Fact::new(
                                net,
                                Provenance::PartDb {
                                    file: entry.file.clone(),
                                    entry: entry.entry.clone(),
                                },
                            )
                        });
                }
            }
            if pin.pull.is_none() {
                pin.pull = self.known_pull(*p);
            }
            let has_levels = !pin
                .what
                .as_ref()
                .is_some_and(|what| no_signal(what.value) || what.value == PinUse::NoConnect);
            if pin.supply.is_none() && has_levels {
                pin.supply.clone_from(&only_supply);
            }
            assume_cmos(pin, &inst.name, &part_text, &context);
        }
        pins
    }

    /// The symbol's pins by number
    fn definitions(&self, part: &Part) -> BTreeMap<&'a str, &'a PinDef> {
        part.symbol
            .map(|s| {
                self.view.board.symbols[s.index()]
                    .pins
                    .iter()
                    .map(|d| (d.number.as_str(), d))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// What a pin is for, how it drives and the pull its internals give it
    fn used(
        &self,
        id: PinId,
        text: &PinText,
        definition: Option<&PinDef>,
        context: &Context,
    ) -> Pin {
        let board = self.view.board;
        let inst = board.pin(id);
        let role = board.internals.roles.get(&id).and_then(|r| r.resolve());
        let what = role
            .and_then(|r| {
                let what = role_use(r.value.kind)?;
                Some(r.clone().map(|_| what))
            })
            .or_else(|| self.named_use(id, inst, text, definition, context));
        let drive = role
            .and_then(|r| {
                let drive = role_drive(r.value.kind)?;
                Some(r.clone().map(|_| drive))
            })
            .or_else(|| typed_drive(inst, what.as_ref()));
        let pull = role.and_then(|r| {
            let side = match r.value.pull? {
                Pull::Up => PullSide::Up,
                Pull::Down => PullSide::Down,
            };
            Some(r.clone().map(|role| InnerPull {
                side,
                ohms: None,
                doc: role.signal,
            }))
        });
        Pin {
            what,
            drive,
            pull,
            ..Pin::default()
        }
    }

    /// The use by the pin's name and type, with what the vendor's pin data and the net add for an MCU's port
    fn named_use(
        &self,
        id: PinId,
        inst: &PinInst,
        text: &PinText,
        definition: Option<&PinDef>,
        context: &Context,
    ) -> Option<Fact<PinUse>> {
        let mcu = self.mcu.pins.get(&id);
        let reading = read(text, context);
        let port = match reading {
            Some(r) => r.what == PinUse::Gpio,
            None => mcu.is_some(),
        };
        if port && context.class.is_programmable() {
            let functions = std::iter::once(inst.name.as_str())
                .chain(
                    definition
                        .into_iter()
                        .flat_map(|d| d.alternates.iter().map(|a| a.name.as_str())),
                )
                .chain(
                    mcu.into_iter()
                        .flat_map(|m| m.signals.iter().map(|s| s.signal.as_str())),
                );
            let found = self.port_use(inst, functions);
            if found.is_some() {
                return found;
            }
        }
        let Some(Reading {
            what,
            assumed,
            by_type,
        }) = reading
        else {
            return mcu.map(|m| {
                Fact::new(
                    PinUse::Gpio,
                    Provenance::Vendor {
                        name: "MCU pin data".to_owned(),
                    },
                )
                .with_note(m.gpio.clone())
            });
        };
        if by_type {
            return Some(inst.etype.resolve()?.clone().map(|_| what));
        }
        let class = context.class.name();
        Some(Fact::new(
            what,
            if assumed {
                Provenance::Assumed {
                    rule: format!("pin name `{}` on a {class}, usual polarity", inst.name),
                }
            } else {
                Provenance::Derived {
                    rule: format!("pin name `{}` on a {class}", inst.name),
                }
            },
        ))
    }

    /// What a port is used for on this board: an oscillator pin with a crystal on its net, or the analog function
    /// chosen in the schematic
    fn port_use<'n>(
        &self,
        inst: &PinInst,
        mut functions: impl Iterator<Item = &'n str>,
    ) -> Option<Fact<PinUse>> {
        let derived = |what: PinUse, rule: String| Fact::new(what, Provenance::Derived { rule });
        if self.on_crystal(inst)
            && let Some(what) = functions.find_map(oscillator_use)
        {
            return Some(derived(
                what,
                "oscillator pin with a crystal on its net".to_owned(),
            ));
        }
        let alt = inst.alt.as_ref()?;
        let chosen = alt.to_uppercase();
        let what = if chosen.contains("ADC") && chosen.contains("IN") {
            PinUse::AnalogInput
        } else if chosen.contains("DAC") && chosen.contains("OUT") {
            PinUse::AnalogOutput
        } else {
            return None;
        };
        Some(derived(what, format!("alternate function `{alt}` chosen")))
    }

    fn on_crystal(&self, inst: &PinInst) -> bool {
        let board = self.view.board;
        inst.net.is_some_and(|net| {
            board.net(net).pins.iter().any(|p| {
                let part = board.pin(*p).part;
                self.classes.get(part) == PartClass::Crystal && self.view.fitted(part)
            })
        })
    }

    /// The net of the only supply of a part; a part with several has none that is certain
    fn only_supply(&self, pins: &[(PinId, Pin)]) -> Option<Fact<NetId>> {
        let nets: BTreeSet<NetId> = pins
            .iter()
            .filter(|(_, pin)| pin.what.as_ref().is_some_and(|f| f.value == PinUse::Supply))
            .filter_map(|(id, _)| self.view.board.pin(*id).net)
            .filter(|net| !self.power.is_ground(*net))
            .collect();
        let mut nets = nets.into_iter();
        let net = nets.next()?;
        nets.next().is_none().then(|| {
            Fact::new(
                net,
                Provenance::Derived {
                    rule: "the part's only supply".to_owned(),
                },
            )
        })
    }

    /// The net of the part's supply pin the data names
    fn supply_by_name(&self, part: &Part, name: &str) -> Option<NetId> {
        let board = self.view.board;
        let mut best: Option<(Same, NetId)> = None;
        for pin in part.pins.iter().map(|p| board.pin(*p)) {
            if let (Some(net), Some(same)) = (pin.net, same_pin(name, &pin.name))
                && best.is_none_or(|(found, _)| same > found)
            {
                best = Some((same, net));
            }
        }
        best.map(|(_, net)| net)
    }

    fn known_pull(&self, pin: PinId) -> Option<Fact<InnerPull>> {
        let known = internal_pull(self.view.board, pin)?;
        let doc = known.source.to_owned();
        let ohms = known.kohm_max.is_finite().then(|| Figure {
            min: Some(known.kohm_min * 1e3),
            max: Some(known.kohm_max * 1e3),
            doc: doc.clone(),
            ..Figure::default()
        });
        let side = match known.direction {
            PullDirection::Up => PullSide::Up,
            PullDirection::Down => PullSide::Down,
        };
        Some(Fact::new(
            InnerPull {
                side,
                ohms,
                doc: doc.clone(),
            },
            Provenance::Datasheet { doc },
        ))
    }
}

/// `PF0-OSC_IN`, `RCC_OSC32_OUT`
fn oscillator_use(function: &str) -> Option<PinUse> {
    let function = function.to_uppercase();
    let (_, end) = function.split_once("OSC")?;
    let end = end.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_');
    if end.starts_with("IN") {
        Some(PinUse::CrystalIn)
    } else if end.starts_with("OUT") {
        Some(PinUse::CrystalOut)
    } else {
        None
    }
}

fn role_use(kind: RoleKind) -> Option<PinUse> {
    match kind {
        RoleKind::Ground => Some(PinUse::Ground),
        RoleKind::SupplyIn => Some(PinUse::Supply),
        RoleKind::SupplyOut | RoleKind::RegulatorOut => Some(PinUse::PowerOutput),
        RoleKind::NotConnected => Some(PinUse::NoConnect),
        RoleKind::Supply
        | RoleKind::Input
        | RoleKind::Output
        | RoleKind::OpenCollector
        | RoleKind::Bidirectional
        | RoleKind::Passive
        | RoleKind::Shield => None,
    }
}

fn role_drive(kind: RoleKind) -> Option<Drive> {
    match kind {
        RoleKind::Input => Some(Drive::Input),
        RoleKind::Output => Some(Drive::PushPull),
        RoleKind::OpenCollector => Some(Drive::OpenDrain),
        RoleKind::Bidirectional => Some(Drive::Bidirectional),
        _ => None,
    }
}

/// A pin that carries power or nothing, so it neither drives a signal nor reads one
fn no_signal(what: PinUse) -> bool {
    matches!(
        what,
        PinUse::Supply
            | PinUse::Ground
            | PinUse::PowerOutput
            | PinUse::SwitchNode
            | PinUse::Bootstrap
            | PinUse::InternalSupply
            | PinUse::Channel
            | PinUse::ExposedPad
    )
}

/// The drive by the electrical type, else by a use that only an input has
fn typed_drive(inst: &PinInst, what: Option<&Fact<PinUse>>) -> Option<Fact<Drive>> {
    if what.is_some_and(|w| no_signal(w.value) || w.value == PinUse::NoConnect) {
        return None;
    }
    let etype = inst.etype.resolve();
    let drive = match etype.map(|t| t.value) {
        Some(EcadPinType::Input) => Some(Drive::Input),
        Some(EcadPinType::Output) => Some(Drive::PushPull),
        Some(EcadPinType::OpenCollector) => Some(Drive::OpenDrain),
        Some(EcadPinType::OpenEmitter) => Some(Drive::OpenSource),
        Some(EcadPinType::TriState) => Some(Drive::Tristate),
        Some(EcadPinType::Bidirectional) => Some(Drive::Bidirectional),
        _ => None,
    };
    if let Some(drive) = drive {
        return etype.map(|t| t.clone().map(|_| drive));
    }
    let what = what?;
    input_use(what.value).then(|| {
        Fact::new(
            Drive::Input,
            Provenance::Derived {
                rule: "the pin's use is an input".to_owned(),
            },
        )
    })
}
