//! The views, one module each. A view registers itself with the shell's menus.

mod boards;
mod buses;
mod calc;
mod findings;
mod mcu;
mod nets;
mod parts;
mod power;
mod trace;

pub use boards::{BoardsQuery, BoardsView};
pub use buses::{BusesQuery, BusesView};
pub use calc::{CalcQuery, CalcView};
pub use findings::{FindingsQuery, FindingsView};
pub use mcu::{McuQuery, McuView};
pub use nets::{NetsQuery, NetsView};
pub(crate) use parts::sheet;
pub use parts::{PartsQuery, PartsView};
pub use power::PowerView;
pub use trace::{TraceQuery, TraceView};
