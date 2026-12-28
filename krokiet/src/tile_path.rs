//! The names from the shown root down to a box of the treemap, shared between the boxes of a folder: a layout of
//! hundreds of thousands of boxes made a vector of strings for each one before.

use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct TilePath(Option<Arc<Link>>);

#[derive(Debug)]
struct Link {
    name: String,
    parent: TilePath,
    len: usize,
}

impl TilePath {
    /// This path with one more name at its end.
    pub fn child(&self, name: &str) -> Self {
        Self(Some(Arc::new(Link {
            name: name.to_owned(),
            parent: self.clone(),
            len: self.len() + 1,
        })))
    }

    pub fn len(&self) -> usize {
        self.0.as_ref().map_or(0, |link| link.len)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    pub fn last(&self) -> Option<&str> {
        self.0.as_ref().map(|link| link.name.as_str())
    }

    /// The names from the root down.
    pub fn names(&self) -> Vec<String> {
        let mut names = Vec::with_capacity(self.len());
        let mut at = self;
        while let Some(link) = &at.0 {
            names.push(link.name.clone());
            at = &link.parent;
        }
        names.reverse();
        names
    }

    /// Whether the names are exactly `names`.
    pub fn is<S: AsRef<str>>(&self, names: &[S]) -> bool {
        if self.len() != names.len() {
            return false;
        }
        let mut at = self;
        for name in names.iter().rev() {
            let Some(link) = &at.0 else {
                return false;
            };
            if link.name != name.as_ref() {
                return false;
            }
            at = &link.parent;
        }
        true
    }
}

impl PartialEq for TilePath {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || (a.len == b.len && a.name == b.name && a.parent == b.parent),
            _ => false,
        }
    }
}

impl Eq for TilePath {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_shares_its_parents_and_compares_by_names() {
        let folder = TilePath::default().child("a").child("b");
        let file = folder.child("c");
        assert_eq!(file.names(), ["a", "b", "c"]);
        assert!(file.is(&["a", "b", "c"]) && !file.is(&["a", "b"]));
        assert_eq!(file.last(), Some("c"));
        assert_eq!(folder, TilePath::default().child("a").child("b"));
        assert!(TilePath::default().is_empty() && TilePath::default().is::<&str>(&[]));
    }
}
