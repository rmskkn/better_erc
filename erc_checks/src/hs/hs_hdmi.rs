//! What `HS-8` and `HS-13` ask of an HDMI connector: which signal each contact carries, by its name

use crate::Ctx;
use erc_analysis::names::diff_half;
use erc_model::class::ConnectorKind;
use erc_model::{PartClass, PartId, PinId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum HdmiContact {
    /// A line of a TMDS pair, data or clock
    Tmds,
    Scl,
    Sda,
    HotPlug,
    /// +5 V from the source
    Supply,
}

pub(super) fn is_hdmi_connector(cx: &Ctx, part: PartId) -> bool {
    matches!(
        cx.classes().get(part),
        PartClass::Connector {
            kind: Some(ConnectorKind::Hdmi | ConnectorKind::MicroHdmi)
        }
    )
}

/// What a contact of an HDMI connector carries; `None` for its shields, grounds and CEC, and for any other part
pub(super) fn hdmi_contact(cx: &Ctx, pin: PinId) -> Option<HdmiContact> {
    let p = cx.board().pin(pin);
    is_hdmi_connector(cx, p.part)
        .then(|| contact_by_name(&p.name))
        .flatten()
}

fn contact_by_name(name: &str) -> Option<HdmiContact> {
    let upper = name.to_uppercase();
    let plain: String = upper.chars().filter(char::is_ascii_alphanumeric).collect();
    let starts = |words: &[&str]| words.iter().any(|w| plain.starts_with(w));
    if diff_half(&upper).is_some() && starts(&["D0", "D1", "D2", "CK", "CLK", "DATA", "TMDS"]) {
        return Some(HdmiContact::Tmds);
    }
    if plain.ends_with("SCL") {
        Some(HdmiContact::Scl)
    } else if plain.ends_with("SDA") {
        Some(HdmiContact::Sda)
    } else if starts(&["HPD", "HOTPLUG"]) {
        Some(HdmiContact::HotPlug)
    } else if starts(&["5V"]) {
        Some(HdmiContact::Supply)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contacts() {
        for (name, contact) in [
            ("D2+", Some(HdmiContact::Tmds)),
            ("CK-", Some(HdmiContact::Tmds)),
            ("TMDS_DATA1_P", Some(HdmiContact::Tmds)),
            ("D2S", None),
            ("SCL", Some(HdmiContact::Scl)),
            ("DDC_SDA", Some(HdmiContact::Sda)),
            ("Hot Plug Detect", Some(HdmiContact::HotPlug)),
            ("+5V", Some(HdmiContact::Supply)),
            ("CEC", None),
        ] {
            assert_eq!(contact_by_name(name), contact, "{name}");
        }
    }
}
