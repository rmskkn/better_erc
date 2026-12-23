//! What the view asks, and which rows of the answer it shows.

use super::panel::NetsFilter;
use crate::session::Query;
use better_erc::lookup::NetPower;
use better_erc::workspace::Selection;
use better_erc::workspace::query::NetRow;
use serde::{Deserialize, Serialize};

/// Every net on the selected boards, by name
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NetsQuery;

impl Query for NetsQuery {
    type Answer = Vec<NetRow>;

    fn run(&self, on: &Selection) -> Vec<NetRow> {
        on.nets()
    }
}

/// Which nets show. It is no part of the query: a letter typed asks nothing again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct NetFilter {
    /// A part of the name or the class, in any case
    pub(super) text: String,
    /// Rails and grounds only
    pub(super) power_only: bool,
}

impl NetFilter {
    /// The places in `nets` of those that show under the page's filter `on_page`
    pub(super) fn rows(&self, nets: &[NetRow], on_page: Option<&NetsFilter>) -> Vec<usize> {
        let text = self.text.trim().to_lowercase();
        let has_text = |t: &str| t.to_lowercase().contains(&text);
        let shows = |n: &NetRow| {
            let is_power = !matches!(n.power, NetPower::Signal);
            on_page.is_none_or(|f| f.shows(n))
                && (is_power || !self.power_only)
                && (has_text(&n.net.name) || n.class.as_deref().is_some_and(has_text))
        };
        (0..nets.len()).filter(|i| shows(&nets[*i])).collect()
    }
}
