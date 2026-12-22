//! Which pins of a connector sit side by side, from the rows and columns in its footprint or symbol name
//! (`PinHeader_2x05_P2.54mm`, `Conn_02x05_Odd_Even`), for `CONN-18` and `CONN-19`; and whether the board's designer
//! chose which net goes on which pin

use super::conn_15::claimed;
use crate::Ctx;
use erc_analysis::connector::is_shell_pin;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId, PinId, PinInst};

/// A contact and its net
pub(super) type Contact = (PinId, NetId);

/// How pins are numbered over the rows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    Single,
    /// 1, 3, 5 in one row, 2, 4, 6 in the other
    OddEven,
    /// 1 to N in one row, N+1 to 2N in the other in the same direction
    TopBottom,
    /// 1 to N in one row, N+1 to 2N back along the other
    CounterClockwise,
}

/// The pin positions of a connector of one or two rows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rows {
    columns: u32,
    order: Order,
}

/// The rows and columns a name states (`1x04`, `02x05`), one or two rows only
fn grid(name: &str) -> Option<(u32, u32)> {
    let number = |s: &str| -> Option<u32> {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse().ok())
            .flatten()
    };
    name.split(['_', '-', ' ']).find_map(|word| {
        let (rows, columns) = word.split_once('x')?;
        let (rows, columns) = (number(rows)?, number(columns)?);
        (matches!(rows, 1 | 2) && (1..=1000).contains(&columns)).then_some((rows, columns))
    })
}

/// The two-row numbering a symbol name states (`Conn_02x05_Odd_Even`)
fn symbol_order(symbol: &str) -> Option<Order> {
    if symbol.contains("Odd_Even") {
        Some(Order::OddEven)
    } else if symbol.contains("Top_Bottom") {
        Some(Order::TopBottom)
    } else if symbol.contains("Counter_Clockwise") {
        Some(Order::CounterClockwise)
    } else {
        None
    }
}

/// A pin header or socket by its footprint name
fn is_pin_header(footprint: &str) -> bool {
    footprint.contains("PinHeader") || footprint.contains("PinSocket")
}

impl Rows {
    /// The rows a footprint and a symbol name (both without their library) state. The footprint decides where there
    /// is one: a two-row header or box header is numbered odd-even; another two-row family numbers its own way, so
    /// only a symbol drawn for a row by row numbering is taken at its word there.
    fn read(footprint: &str, symbol: &str) -> Option<Rows> {
        if footprint.is_empty() {
            if !(symbol.starts_with("Conn_") || symbol.starts_with("Screw_Terminal_")) {
                return None;
            }
            let (rows, columns) = grid(symbol)?;
            let order = if rows == 1 {
                Order::Single
            } else {
                symbol_order(symbol)?
            };
            return Some(Rows { columns, order });
        }
        let (rows, columns) = grid(footprint)?;
        let order = if rows == 1 {
            Order::Single
        } else if is_pin_header(footprint) || footprint.starts_with("IDC") {
            Order::OddEven
        } else {
            symbol_order(symbol).filter(|o| *o != Order::OddEven)?
        };
        Some(Rows { columns, order })
    }

    /// The rows of a connector, `None` where its numbering is not known: no size in the names, or a contact whose
    /// number is none of the size's
    pub(super) fn of(cx: &Ctx, part: PartId) -> Option<Rows> {
        let b = cx.board();
        let bare = |name: &'_ str| name.rsplit(':').next().unwrap_or("").trim().to_owned();
        let footprint = bare(cx.view().field(part, "Footprint").unwrap_or(""));
        let rows = Rows::read(&footprint, &bare(&b.part(part).lib_id))?;
        b.part(part)
            .pins
            .iter()
            .map(|p| b.pin(*p))
            .filter(|p| !is_shell_pin(p))
            .all(|p| rows.place(p).is_some())
            .then_some(rows)
    }

    /// Row and column of a pin
    fn place(self, pin: &PinInst) -> Option<(u32, u32)> {
        self.at(pin.number.parse().ok()?)
    }

    fn at(self, number: u32) -> Option<(u32, u32)> {
        let n = number.checked_sub(1)?;
        let rows = if self.order == Order::Single { 1 } else { 2 };
        if n >= rows * self.columns {
            return None;
        }
        Some(match self.order {
            Order::OddEven => (n % 2, n / 2),
            _ if n < self.columns => (0, n),
            Order::CounterClockwise => (1, 2 * self.columns - 1 - n),
            Order::Single | Order::TopBottom => (1, n - self.columns),
        })
    }

    /// The pairs of `contacts` next to each other along a row or straight across the rows, in the contacts' order
    pub(super) fn neighbours(self, cx: &Ctx, contacts: &[Contact]) -> Vec<(Contact, Contact)> {
        let b = cx.board();
        let mut out = Vec::new();
        for (i, x) in contacts.iter().enumerate() {
            for y in &contacts[i + 1..] {
                let (Some(p), Some(q)) = (self.place(b.pin(x.0)), self.place(b.pin(y.0))) else {
                    continue;
                };
                if p.0.abs_diff(q.0) + p.1.abs_diff(q.1) == 1 {
                    out.push((*x, *y));
                }
            }
        }
        out
    }
}

/// A pin header or socket, which a plug fits tilted or one pin off
pub(super) fn is_unshrouded(cx: &Ctx, part: PartId) -> bool {
    is_pin_header(cx.view().field(part, "Footprint").unwrap_or(""))
}

/// A pin of a generic connector symbol: no name of its own (`~`, its number, `Pin_3`)
fn is_generic(pin: &PinInst) -> bool {
    let name = pin.name.as_str();
    name.is_empty()
        || name == "~"
        || name == pin.number
        || name.strip_prefix("Pin_") == Some(pin.number.as_str())
}

/// Whether the designer chose the pinout: a connector drawn with a generic symbol, of no kind that fixes its pins
/// (USB, HDMI, RJ45, a card socket), with no internals that say what it mates with, and no standard debug header
pub(super) fn own_pinout(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let pins = &b.part(part).pins;
    let kind = match cx.classes().get(part) {
        PartClass::Connector { kind } => kind,
        _ => return false,
    };
    let open_kind = matches!(
        kind,
        None | Some(ConnectorKind::Header | ConnectorKind::TerminalBlock | ConnectorKind::Fpc)
    );
    open_kind
        && pins
            .iter()
            .map(|p| b.pin(*p))
            .all(|p| is_shell_pin(p) || is_generic(p))
        && pins.iter().all(|p| b.internals.role(*p).is_none())
        && claimed(cx, part).is_none()
}

#[cfg(test)]
mod tests {
    use super::{Order, Rows};

    #[test]
    fn rows_from_names() {
        let rows = |columns, order| Some(Rows { columns, order });
        for (footprint, symbol, want) in [
            ("", "Conn_01x04", rows(4, Order::Single)),
            ("", "Conn_02x05_Odd_Even", rows(5, Order::OddEven)),
            ("", "Screw_Terminal_01x03", rows(3, Order::Single)),
            ("", "USB_A", None),
            (
                "PinHeader_2x05_P2.54mm_Vertical",
                "Conn_01x10",
                rows(5, Order::OddEven),
            ),
            (
                "JST_XH_B3B-XH-A_1x03_P2.50mm_Vertical",
                "Conn_01x03",
                rows(3, Order::Single),
            ),
            (
                "Hirose_FH12-10S-0.5SH_1x10-1MP_P0.50mm_Horizontal",
                "Conn_01x10_MountingPin",
                rows(10, Order::Single),
            ),
            (
                "Molex_Micro-Fit_3.0_43045-0612_2x03_P3.00mm_Vertical",
                "Conn_02x03_Odd_Even",
                None,
            ),
            (
                "Molex_Micro-Fit_3.0_43045-0612_2x03_P3.00mm_Vertical",
                "Conn_02x03_Top_Bottom",
                rows(3, Order::TopBottom),
            ),
            ("XT30U-M", "Conn_01x02", None),
        ] {
            assert_eq!(Rows::read(footprint, symbol), want, "{footprint} {symbol}");
        }
    }

    #[test]
    fn positions() {
        let at = |order, numbers: [u32; 4]| {
            let rows = Rows { columns: 3, order };
            numbers.map(|n| rows.at(n))
        };
        assert_eq!(
            at(Order::Single, [1, 3, 4, 0]),
            [Some((0, 0)), Some((0, 2)), None, None]
        );
        assert_eq!(
            at(Order::OddEven, [1, 2, 5, 7]),
            [Some((0, 0)), Some((1, 0)), Some((0, 2)), None]
        );
        assert_eq!(
            at(Order::TopBottom, [3, 4, 6, 7]),
            [Some((0, 2)), Some((1, 0)), Some((1, 2)), None]
        );
        assert_eq!(
            at(Order::CounterClockwise, [3, 4, 6, 7]),
            [Some((0, 2)), Some((1, 2)), Some((1, 0)), None]
        );
    }
}
