//! What sets the level of an MCU's boot or reset pin while no firmware runs

use crate::Ctx;
use crate::drv::drv_21_rest::Network;
use crate::leak::leak_4::closed_at_rest;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_model::class::SwitchKind;
use erc_model::part_data::ResetRole;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeSet, VecDeque};

/// Most resistors, ferrites or closed jumpers between a pin and the rail or ground that sets its level
const PARTS_MAX: usize = 3;

/// Most pins of a header whose jumper cap joins a pin to a rail or to ground
const SELECT_PINS_MAX: usize = 3;

/// A rail or ground that holds a net through resistors, or directly
pub(crate) struct Tie {
    pub to: NetId,
    /// From the pin's net; empty for a pin on the rail itself
    pub parts: Vec<PartId>,
    /// The sum of the resistors; `None` when a value does not read
    pub ohms: Option<f64>,
}

/// What sets a net's level without firmware
#[derive(Default)]
pub(crate) struct Level {
    /// To rails
    pub up: Vec<Tie>,
    /// To grounds
    pub down: Vec<Tie>,
    /// The nets joined to the pin through resistors, its own included, rails and grounds not
    pub nets: BTreeSet<NetId>,
    /// The share of the rail the net stands at, with ties to rails and to grounds whose values all read
    divided: Option<f64>,
}

/// The MCU pins with a role at reset, in pin order
pub(crate) fn with_role(cx: &Ctx, role: ResetRole) -> impl Iterator<Item = PinId> {
    cx.mcu_pins()
        .reset_roles
        .iter()
        .filter(move |(_, roles)| roles.contains(&role))
        .map(|(pin, _)| *pin)
}

/// The source of a pin's role at reset
pub(crate) fn role_source() -> Provenance {
    Provenance::Vendor {
        name: "MCU pin data".into(),
    }
}

/// The rails and grounds that hold a net through resistors, ferrites, fuses and closed jumpers. A diode, a switch
/// or a transistor holds nothing for certain.
pub(crate) fn level(cx: &Ctx, net: NetId) -> Level {
    let power = cx.power();
    let mut out = Level::default();
    let mut queue = VecDeque::from([Tie {
        to: net,
        parts: Vec::new(),
        ohms: Some(0.0),
    }]);
    while let Some(tie) = queue.pop_front() {
        if power.is_ground(tie.to) {
            out.down.push(tie);
            continue;
        }
        if power.is_rail(tie.to) {
            out.up.push(tie);
            continue;
        }
        if !out.nets.insert(tie.to) || tie.parts.len() >= PARTS_MAX {
            continue;
        }
        for edge in cx.conduction().edges_at(tie.to) {
            let ohms = match edge.element {
                Element::Resistor(ohms) => ohms,
                Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => Some(0.0),
                _ => continue,
            };
            let mut parts = tie.parts.clone();
            parts.push(edge.part);
            queue.push_back(Tie {
                to: edge.far(tie.to),
                parts,
                ohms: tie.ohms.zip(ohms).map(|(a, b)| a + b),
            });
        }
    }
    if !out.up.is_empty() && !out.down.is_empty() {
        out.divided = Network::of_resistors(cx, net, &out.nets).and_then(|n| n.share(cx));
    }
    out
}

impl Level {
    /// The tie with the least resistance; one whose value does not read comes last
    pub fn strongest(ties: &[Tie]) -> Option<&Tie> {
        let ohms = |t: &Tie| t.ohms.unwrap_or(f64::INFINITY);
        ties.iter().min_by(|a, b| ohms(a).total_cmp(&ohms(b)))
    }

    /// The share of the rail the net stands at: 1 with ties to rails only, 0 with ties to grounds only. `None`
    /// without a tie, or with both and a value that does not read.
    pub fn share(&self) -> Option<f64> {
        match (self.up.is_empty(), self.down.is_empty()) {
            (true, true) => None,
            (false, true) => Some(1.0),
            (true, false) => Some(0.0),
            (false, false) => self.divided,
        }
    }

    /// The fitted pins of other parts on the nets of `pin`
    pub fn others<'c>(&'c self, cx: &'c Ctx, pin: PinId) -> impl Iterator<Item = PinId> + 'c {
        let b = cx.board();
        let own = b.pin(pin).part;
        self.nets
            .iter()
            .flat_map(move |net| net_pins(b, *net))
            .filter(move |p| b.pin(*p).part != own && cx.fitted(b.pin(*p).part))
    }

    /// Whether anything but a resistor on the nets of `pin` might hold its level: a pin of an IC, firmware included, a
    /// connector, a transistor, a switch or a diode. A push button does not: nobody presses it at power-up.
    pub fn may_be_held(&self, cx: &Ctx, pin: PinId) -> bool {
        self.others(cx, pin).any(|p| {
            let part = cx.board().pin(p).part;
            let class = cx.classes().get(part);
            class.is_ic()
                || class.is_connector()
                || class.is_transistor()
                || (class.is_switch() && !is_button(cx, part))
                || class.is_diode()
        })
    }

    /// Whether another part may set the level itself: a push-pull output, a transistor or switch to ground or a
    /// rail, a three-pin header for a jumper cap. A push button to one of them leaves the level to the resistors
    /// until it is pressed. An open-drain output only pulls low when it is told to, and the firmware of another MCU
    /// does not run yet.
    pub fn set_by_part(&self, cx: &Ctx, pin: PinId) -> bool {
        let latched = |e: &Edge| e.element == Element::Switch && !is_button(cx, e.part);
        self.always_set_by_part(cx, pin) || !self.through(cx, latched).is_empty()
    }

    /// [`Level::set_by_part`] at every moment: a switch to one rail leaves the net open in its other position, a
    /// switch between a rail and a ground does not
    pub fn always_set_by_part(&self, cx: &Ctx, pin: PinId) -> bool {
        let thrown = self.through(cx, |e| e.element == Element::Switch);
        self.driven(cx, pin)
            || self.channelled(cx)
            || (thrown.iter().any(|net| cx.power().is_rail(*net))
                && thrown.iter().any(|net| cx.power().is_ground(*net)))
    }

    /// Whether a transistor or an analog switch joins the net to a rail or a ground
    fn channelled(&self, cx: &Ctx) -> bool {
        !self
            .through(cx, |e| {
                matches!(e.element, Element::PassGate | Element::Transistor { .. })
            })
            .is_empty()
    }

    /// The rails and grounds behind one element of a wanted kind
    fn through(&self, cx: &Ctx, wanted: impl Fn(&Edge) -> bool) -> Vec<NetId> {
        let mut out = Vec::new();
        for net in &self.nets {
            for edge in cx.conduction().edges_at(*net) {
                let far = edge.far(*net);
                if wanted(edge) && cx.power().is_power_net(far) {
                    out.push(far);
                }
            }
        }
        out
    }

    /// Whether an IC's output or a jumper cap on a header holds the net
    fn driven(&self, cx: &Ctx, pin: PinId) -> bool {
        let b = cx.board();
        self.others(cx, pin).any(|p| {
            let part = b.pin(p).part;
            let class = cx.classes().get(part);
            if class.is_connector() {
                return selects(cx, part);
            }
            class.is_ic()
                && !class.is_programmable()
                && matches!(
                    cx.pins().drive(p),
                    None | Some(Drive::PushPull | Drive::OpenSource)
                )
        })
    }
}

/// Whether a header's other pins are a rail and a ground, for a jumper cap to one of them
fn selects(cx: &Ctx, header: PartId) -> bool {
    let b = cx.board();
    let pins = &b.part(header).pins;
    let on =
        |wanted: &dyn Fn(NetId) -> bool| pins.iter().any(|p| b.pin(*p).net.is_some_and(wanted));
    pins.len() <= SELECT_PINS_MAX
        && on(&|net| cx.power().is_rail(net))
        && on(&|net| cx.power().is_ground(net))
}

/// Whether a part is a push button that is open until somebody presses it
fn is_button(cx: &Ctx, part: PartId) -> bool {
    let momentary = PartClass::Switch {
        kind: Some(SwitchKind::Momentary),
    };
    cx.classes().get(part) == momentary
        && !cx.conduction().edges.iter().any(|e| {
            e.part == part && e.element == Element::Switch && closed_at_rest(cx, e).is_some()
        })
}
