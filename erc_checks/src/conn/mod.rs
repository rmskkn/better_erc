//! `CONN` - connectors: IC pins straight on connector pins, connectors without ground or with few grounds, micro
//! HDMI wired as type A, floating shells, look-alike connectors with incompatible pinouts; shell pins by name
//! ([`erc_analysis::connector`])

pub(crate) mod conn_1;
mod conn_10;
mod conn_11;
mod conn_12;
pub(crate) mod conn_12_rating;
mod conn_13;
mod conn_14;
mod conn_15;
mod conn_16;
mod conn_17;
mod conn_18;
mod conn_18_rows;
mod conn_19;
mod conn_2;
mod conn_20;
mod conn_3;
mod conn_4;
mod conn_5;
mod conn_6;
mod conn_7;
mod conn_8;
mod conn_9;
mod mated;
pub(crate) mod protect;

use crate::Ctx;
use crate::usb::connected;
use erc_analysis::connector::is_shell_pin;
use erc_model::{NetId, PartId, PinId};

/// The fitted connectors
pub(crate) fn connectors(cx: &Ctx) -> Vec<PartId> {
    cx.view()
        .fitted_components()
        .filter(|p| cx.classes().get(*p).is_connector())
        .collect()
}

/// A connector's contact pins (no shell or mounting pins) that are connected, with their nets
pub(crate) fn contacts(cx: &Ctx, part: PartId) -> Vec<(PinId, NetId)> {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .filter(|p| !is_shell_pin(b.pin(**p)))
        .filter_map(|p| Some((*p, connected(cx, *p)?)))
        .collect()
}

/// A pin number as a position along the connector (`12`), when it is one
pub(crate) fn position(cx: &Ctx, pin: PinId) -> Option<u32> {
    cx.board().pin(pin).number.parse().ok()
}
