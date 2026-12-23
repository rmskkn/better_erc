//! What a list keeps between frames.

use crate::session::{Focus, Request};
use better_erc::workspace::ItemRef;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Which rows of an answer `T` show under the filter or order `K`, worked out only when one of them changes
#[derive(Debug)]
pub struct Shown<T, K> {
    of: Option<(Arc<T>, K)>,
    rows: Vec<usize>,
}

impl<T, K> Default for Shown<T, K> {
    fn default() -> Self {
        Shown {
            of: None,
            rows: Vec::new(),
        }
    }
}

impl<T, K: Clone + PartialEq> Shown<T, K> {
    /// The places of the rows that show, from `choose` when `answer` or `key` is another than in the last call
    pub fn rows(
        &mut self,
        answer: &Arc<T>,
        key: &K,
        choose: impl FnOnce(&T, &K) -> Vec<usize>,
    ) -> &[usize] {
        let is_same = |(a, k): &(Arc<T>, K)| Arc::ptr_eq(a, answer) && k == key;
        if !self.of.as_ref().is_some_and(is_same) {
            self.rows = choose(answer, key);
            self.of = Some((answer.clone(), key.clone()));
        }
        &self.rows
    }

    /// How many rows showed in the last call of [`Shown::rows`]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether no row showed in the last call of [`Shown::rows`]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// Scrolls a list to what was selected in another view.
///
/// Several rows can have a selected item, such as every one with a pin on ground. A list whose rows share items calls
/// [`Follow::own`] with what it asks for, or a click would scroll it to the first of them.
#[derive(Debug, Default)]
pub struct Follow {
    seen: Arc<BTreeSet<ItemRef>>,
    is_own: bool,
}

impl Follow {
    /// The row to scroll to in this frame: `place`'s after the selection changed, else none
    pub fn row(&mut self, focus: &Focus, place: impl FnOnce() -> Option<usize>) -> Option<usize> {
        let is_own = std::mem::take(&mut self.is_own);
        if self.seen == focus.selection {
            return None;
        }
        self.seen = focus.selection.clone();
        if is_own { None } else { place() }
    }

    /// Takes a selection among the view's own requests of this frame as seen: the list stays where it is
    pub fn own(&mut self, requests: &[Request]) {
        self.is_own |= requests.iter().any(Request::selects);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_chosen_again_only_after_a_change() {
        let mut shown = Shown::default();
        let answer = Arc::new(vec![1, 2, 3]);
        let above = |a: &Vec<i32>, k: &i32| (0..a.len()).filter(|i| a[*i] > *k).collect();
        assert_eq!(shown.rows(&answer, &1, above), [1, 2]);
        assert_eq!(
            shown.rows(&answer, &1, |_, _| panic!("asked again")),
            [1, 2]
        );
        assert_eq!(shown.rows(&answer, &2, above), [2]);
        assert_eq!(shown.rows(&Arc::new(vec![3]), &2, above), [0]);
    }

    #[test]
    fn a_list_follows_a_new_selection_once() {
        let mut follow = Follow::default();
        let item = "p:b/U1".parse().unwrap();
        let focus = Focus {
            selection: Arc::new([item].into()),
            ..Focus::default()
        };
        assert_eq!(follow.row(&Focus::default(), || Some(1)), None);
        assert_eq!(follow.row(&focus, || Some(4)), Some(4));
        assert_eq!(follow.row(&focus, || Some(4)), None);
    }

    #[test]
    fn a_list_stays_after_a_click_of_its_own() {
        let mut follow = Follow::default();
        let focus = |item: &str| Focus {
            selection: Arc::new([item.parse().unwrap()].into()),
            ..Focus::default()
        };
        follow.own(&[Request::Select(vec!["p:b/U1".parse().unwrap()])]);
        assert_eq!(follow.row(&focus("p:b/U1"), || Some(0)), None);
        assert_eq!(follow.row(&focus("p:b/U2"), || Some(2)), Some(2));
        // The same items again change nothing: the next change is another view's
        follow.own(&[Request::Select(vec!["p:b/U2".parse().unwrap()])]);
        assert_eq!(follow.row(&focus("p:b/U2"), || Some(0)), None);
        assert_eq!(follow.row(&focus("p:b/U1"), || Some(1)), Some(1));
    }
}
