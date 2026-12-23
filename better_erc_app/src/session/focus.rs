//! What the views share beside the projects: the selected items, the items under the pointer and the scope.

use super::{Session, lock};
use better_erc::workspace::{ItemRef, ProjectName, Scope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The items selected and hovered in any view, as they are in this frame; cheap to clone
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Focus {
    /// The scope of the views that have none of their own: the project of the tab in front
    pub scope: Scope,
    /// What the inspector shows
    pub selection: Arc<BTreeSet<ItemRef>>,
    /// What is under the pointer: every view outlines it
    pub hover: Arc<BTreeSet<ItemRef>>,
}

impl Focus {
    /// Whether one of `items` is selected; a net is given with all its members
    pub fn selects(&self, items: &[ItemRef]) -> bool {
        items.iter().any(|i| self.selection.contains(i))
    }

    /// Whether one of `items` is under the pointer in some view
    pub fn hovers(&self, items: &[ItemRef]) -> bool {
        items.iter().any(|i| self.hover.contains(i))
    }
}

/// The scope a view keeps with its layout: one of its own, or that of the project tab in front
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ViewScope(pub Option<Scope>);

impl ViewScope {
    /// The scope the view asks in now
    pub fn of(&self, focus: &Focus) -> Scope {
        self.0.clone().unwrap_or_else(|| focus.scope.clone())
    }
}

/// [`Focus`], and the hover of the frame that is being drawn
#[derive(Debug, Default)]
pub(super) struct State {
    now: Focus,
    next_hover: BTreeSet<ItemRef>,
}

impl State {
    pub(super) fn select(&mut self, items: Vec<ItemRef>) {
        self.now.selection = Arc::new(items.into_iter().collect());
    }

    /// Takes `items` out of the selection when all are in it, else adds them
    pub(super) fn toggle(&mut self, items: Vec<ItemRef>) {
        let selection = Arc::make_mut(&mut self.now.selection);
        if items.iter().all(|i| selection.contains(i)) {
            for item in &items {
                selection.remove(item);
            }
        } else {
            selection.extend(items);
        }
    }

    pub(super) fn hover(&mut self, items: Vec<ItemRef>) {
        self.next_hover.extend(items);
    }

    pub(super) fn scope(&self) -> &Scope {
        &self.now.scope
    }

    pub(super) fn set_scope(&mut self, scope: Scope) {
        self.now.scope = scope;
    }

    /// Ends a frame: what was hovered in it is lit in the next. Whether that changes the picture.
    fn end_frame(&mut self) -> bool {
        let hover = std::mem::take(&mut self.next_hover);
        let changed = hover != *self.now.hover;
        if changed {
            self.now.hover = Arc::new(hover);
        }
        changed
    }

    /// Forgets the items of a closed project; the views go on to `next`
    pub(super) fn forget(&mut self, project: &ProjectName, next: Option<ProjectName>) {
        Arc::make_mut(&mut self.now.selection).retain(|i| i.project != *project);
        if self.now.scope.project() == Some(project) {
            self.now.scope = next.map_or_else(Scope::default, Scope::System);
        }
    }
}

impl Session {
    /// The selection, the hover and the scope as they are in this frame
    pub fn focus(&self) -> Focus {
        lock(&self.0.focus).now.clone()
    }

    /// Ends a frame; whether another one must follow to light what the pointer is on now
    pub(crate) fn end_frame(&self) -> bool {
        lock(&self.0.focus).end_frame()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(names: &[&str]) -> Vec<ItemRef> {
        names
            .iter()
            .map(|n| format!("p:b/{n}").parse().unwrap())
            .collect()
    }

    #[test]
    fn the_hover_of_a_frame_is_lit_in_the_next() {
        let mut state = State::default();
        state.hover(items(&["U1"]));
        assert!(!state.now.hovers(&items(&["U1"])));
        assert!(state.end_frame());
        assert!(state.now.hovers(&items(&["U2", "U1"])));
        state.hover(items(&["U1"]));
        assert!(!state.end_frame(), "a pointer at rest repaints nothing");
        assert!(state.end_frame());
        assert!(state.now.hover.is_empty());
    }

    #[test]
    fn a_toggle_adds_then_removes() {
        let mut state = State::default();
        state.select(items(&["U1"]));
        state.toggle(items(&["U1", "U2"]));
        assert_eq!(state.now.selection.len(), 2);
        state.toggle(items(&["U1", "U2"]));
        assert!(state.now.selection.is_empty());
    }

    #[test]
    fn a_closed_project_leaves_the_focus() {
        let mut state = State::default();
        let project = items(&["U1"])[0].project.clone();
        state.select(items(&["U1"]));
        state.set_scope(Scope::Project(project.clone()));
        let next = ProjectName::new("next").unwrap();
        state.forget(&project, Some(next.clone()));
        assert!(state.now.selection.is_empty());
        assert_eq!(state.now.scope, Scope::System(next.clone()));
        state.forget(&next, None);
        assert_eq!(state.now, Focus::default());
    }
}
