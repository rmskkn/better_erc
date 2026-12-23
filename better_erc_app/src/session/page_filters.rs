//! The filter of each page: what a click in the page's panel chose. A project keeps one filter per page, which every
//! view of the page follows while it shows that project, and which is saved with the project's tab.
//!
//! | Need | Call |
//! |---|---|
//! | The filters of the project a view shows | [`Session::filters`] with the view's scope |
//! | To set or clear one | [`Request::Filter`](super::Request::Filter) with `Some` or `None` |
//!
//! A page with a new filter adds one line to `page_filters!` below.

use super::{Session, lock};
use crate::views::{
    BoardsFilter, BusesFilter, CompareFilter, FindingsFilter, McuFilter, NetsFilter, PartsFilter,
    PowerFilter, ReviewFilter,
};
use better_erc::workspace::Scope;
use serde::{Deserialize, Serialize};

/// What a page's panel can filter by
pub trait GroupFilter: Clone + PartialEq + Into<PageFilter> {
    /// The group's name, as the panel's row and the view's toolbar show it
    fn label(&self) -> String;
}

macro_rules! page_filters {
    ($($field:ident: $page:ident($filter:ty),)*) => {
        /// The filter of each page; `None`: the page shows everything
        #[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct PageFilters {
            $(
                #[serde(skip_serializing_if = "Option::is_none")]
                pub $field: Option<$filter>,
            )*
        }

        /// The new filter of one page
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum PageFilter {
            $($page($filter),)*
        }

        /// A page whose filter goes
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum FilteredPage {
            $($page,)*
        }

        impl PageFilter {
            /// The page it is for
            pub fn page(&self) -> FilteredPage {
                match self {
                    $(PageFilter::$page(_) => FilteredPage::$page,)*
                }
            }
        }

        impl PageFilters {
            fn set(&mut self, filter: PageFilter) {
                match filter {
                    $(PageFilter::$page(filter) => self.$field = Some(filter),)*
                }
            }

            fn clear(&mut self, page: FilteredPage) {
                match page {
                    $(FilteredPage::$page => self.$field = None,)*
                }
            }
        }

        $(
            impl From<$filter> for PageFilter {
                fn from(filter: $filter) -> PageFilter {
                    PageFilter::$page(filter)
                }
            }
        )*
    };
}

page_filters! {
    findings: Findings(FindingsFilter),
    parts: Parts(PartsFilter),
    nets: Nets(NetsFilter),
    power: Power(PowerFilter),
    boards: Boards(BoardsFilter),
    buses: Buses(BusesFilter),
    mcu: Mcu(McuFilter),
    compare: Compare(CompareFilter),
    review: Review(ReviewFilter),
}

impl Session {
    /// The filters of the project `scope` is about; for all projects at once, those of the project in front
    pub fn filters(&self, scope: &Scope) -> PageFilters {
        let front = self.focus().scope;
        let project = scope.project().or(front.project());
        let opened = lock(&self.0.opened);
        let project = project.and_then(|p| opened.get(p));
        project.map(|p| p.filters.clone()).unwrap_or_default()
    }

    /// Sets the filter of a page
    pub(super) fn set_filter(&self, scope: &Scope, filter: PageFilter) {
        self.change_filters(scope, |filters| filters.set(filter));
    }

    /// Shows everything on a page again
    pub(super) fn clear_filter(&self, scope: &Scope, page: FilteredPage) {
        self.change_filters(scope, |filters| filters.clear(page));
    }

    fn change_filters(&self, scope: &Scope, change: impl FnOnce(&mut PageFilters)) {
        let front = self.focus().scope;
        let Some(project) = scope.project().or(front.project()) else {
            return;
        };
        if let Some(opened) = lock(&self.0.opened).get_mut(project) {
            change(&mut opened.filters);
        }
    }

    /// Whether a page with a panel shows it, not the list of pages
    pub fn shows_page_panel(&self) -> bool {
        *lock(&self.0.page_panel)
    }

    pub(crate) fn show_page_panel(&self, show: bool) {
        *lock(&self.0.page_panel) = show;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filter_goes_to_its_page_and_survives_a_restart() {
        let mut filters = PageFilters::default();
        filters.set(PartsFilter::NotFitted.into());
        filters.set(NetsFilter::OnePin.into());
        filters.clear(FilteredPage::Nets);
        assert_eq!(filters.parts, Some(PartsFilter::NotFitted));
        assert_eq!(filters.nets, None);
        let text = serde_json::to_string(&filters).unwrap();
        assert_eq!(serde_json::from_str::<PageFilters>(&text).unwrap(), filters);
    }
}
