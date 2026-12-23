//! The views, one module each. A view registers itself with the shell's menus.

pub(crate) mod boards;
pub(crate) mod buses;
mod calc;
pub(crate) mod compare;
pub(crate) mod findings;
pub(crate) mod mcu;
pub(crate) mod nets;
pub(crate) mod parts;
pub(crate) mod power;
pub(crate) mod review;
mod trace;

pub use boards::{BoardsFilter, BoardsQuery, BoardsView};
pub use buses::{BusesFilter, BusesQuery, BusesView};
pub use calc::{CalcQuery, CalcView};
pub use compare::{CompareFilter, CompareQuery, CompareView};
pub use findings::{FindingsFilter, FindingsQuery, FindingsView};
pub use mcu::{McuFilter, McuQuery, McuView};
pub use nets::{NetsFilter, NetsQuery, NetsView};
pub(crate) use parts::sheet;
pub use parts::{PartsFilter, PartsQuery, PartsView};
pub use power::{PowerFilter, PowerView};
pub use review::{ReviewFilter, ReviewQuery, ReviewRow, ReviewView, Reviewed};
pub use trace::{TraceQuery, TraceView};
