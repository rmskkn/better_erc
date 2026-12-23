//! What stands around the views: the inspector on the right, the open projects as tabs and the power states in the
//! top bar. The panels are drawn from a query's answer and return requests, as a view does.

mod inspector;
mod power_state;
mod projects;

pub(crate) use inspector::Inspector;
pub(crate) use power_state::{PICKER, PICKER_WIDTH, PowerStates};
pub(crate) use projects::ProjectTabs;
