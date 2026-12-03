//! Engine-neutral DOM write surface.
//!
//! [`DomWrite`] is the set of document mutations arniko's reactive layer
//! actually performs. It is owned by arniko, not by any rendering engine, so
//! a view can be mounted on whichever backend hosts the document. The bliss
//! implementation lives in [`crate::backend`]; a noonoo implementation is
//! planned (ARNIKO-NOONOO-3 phase 2).
//!
//! Design rules, so that more than one engine can implement it:
//!
//! - Node ids are plain `usize`. A backend maps them to its own handle type.
//! - Names are `&str` (`"div"`, `"class"`). No engine's qualified-name or
//!   attribute types appear in signatures. Elements are created in the HTML
//!   namespace; attributes carry no namespace.
//! - Methods are infallible, as the bliss mutator is. A backend whose own
//!   mutation API returns `Result` decides whether to log or ignore a failed
//!   operation; an invalid node id must never panic.
//! - Reads are limited to what the reactive layer needs: child ids and, for
//!   dirty-region reporting, the last laid-out rectangle.

/// A node's border box in client (viewport) coordinates, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DomRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// An attribute as `(name, value)`. Names are local names without a namespace.
pub type Attr = (String, String);

/// Write access to a document, as used by `View::mount`, `Reactor` bindings and
/// the `DirectDomMutator`.
pub trait DomWrite {
    // -- creation ---------------------------------------------------------

    /// Create a detached HTML element named `tag` with `attrs`.
    fn create_element(&mut self, tag: &str, attrs: &[Attr]) -> usize;

    /// Create a detached text node.
    fn create_text_node(&mut self, text: &str) -> usize;

    // -- tree edits -------------------------------------------------------

    /// Append `children` to `parent`, in order, moving any that are attached.
    fn append_children(&mut self, parent: usize, children: &[usize]);

    /// Insert `nodes` immediately before `anchor`.
    fn insert_nodes_before(&mut self, anchor: usize, nodes: &[usize]);

    /// Insert `nodes` immediately after `anchor`.
    fn insert_nodes_after(&mut self, anchor: usize, nodes: &[usize]);

    /// Replace `anchor` with `nodes`.
    fn replace_node_with(&mut self, anchor: usize, nodes: &[usize]);

    /// Move every child of `old_parent` to the end of `new_parent`.
    fn reparent_children(&mut self, old_parent: usize, new_parent: usize);

    /// Detach `node` from its parent but keep it alive for reattachment.
    fn remove_node(&mut self, node: usize);

    /// Detach `node` and release it (and its subtree) where the engine can.
    fn remove_and_drop_node(&mut self, node: usize);

    /// Detach and release every child of `node`.
    fn remove_and_drop_all_children(&mut self, node: usize);

    // -- content ----------------------------------------------------------

    /// Set a text node's text. On an element the engine may replace its
    /// children with one text node (`textContent`) or ignore the call; callers
    /// only pass text nodes.
    fn set_node_text(&mut self, node: usize, text: &str);

    /// Parse `html` as a fragment and make it the children of `node`.
    fn set_inner_html(&mut self, node: usize, html: &str);

    // -- attributes and style ---------------------------------------------

    /// Set (or replace) an attribute. `name` is a local name; no namespace is
    /// applied (see [`AttrName`]).
    fn set_attribute(&mut self, node: usize, name: &str, value: &str);

    /// Remove an attribute. Absent attributes are not an error.
    fn clear_attribute(&mut self, node: usize, name: &str);

    /// Set one inline style property (`opacity`, `"1"`).
    fn set_style_property(&mut self, node: usize, name: &str, value: &str);

    // -- reads ------------------------------------------------------------

    /// Ids of `node`'s children, in order.
    fn child_ids(&self, node: usize) -> Vec<usize>;

    /// The node's last laid-out border box, if layout has run for it.
    ///
    /// Used only to scope dirty regions. The default reports "unknown", which
    /// makes callers fall back to whole-scene invalidation.
    fn client_rect(&self, _node: usize) -> Option<DomRect> {
        None
    }
}

/// Anything that can name an attribute: a plain `&str` / `String`, or an
/// engine's own qualified name (accepted so older call sites keep compiling).
/// Only the local name is used: a namespaced name (a bliss `QualName` with a
/// prefix or namespace) loses its namespace and becomes a null-namespace
/// attribute. That is safe for bliss because arniko only ever sets plain HTML
/// attributes (`class`, `style`, `id`, `title`), all of which bliss created with
/// an empty namespace (`ns!()`) before this seam too.
pub trait AttrName {
    fn attr_local_name(&self) -> &str;
}

impl AttrName for &str {
    fn attr_local_name(&self) -> &str {
        self
    }
}

impl AttrName for String {
    fn attr_local_name(&self) -> &str {
        self
    }
}

#[cfg(all(test, feature = "reactive"))]
mod tests {
    use super::*;
    use crate::reactive::{Div, Reactor, Text, View};

    /// A recording `DomWrite` with no engine behind it: proves views mount
    /// through the trait alone.
    #[derive(Default)]
    struct Recorder {
        next: usize,
        log: Vec<String>,
    }

    impl DomWrite for Recorder {
        fn create_element(&mut self, tag: &str, attrs: &[Attr]) -> usize {
            self.next += 1;
            self.log
                .push(format!("create <{tag}> attrs={}", attrs.len()));
            self.next
        }
        fn create_text_node(&mut self, text: &str) -> usize {
            self.next += 1;
            self.log.push(format!("text {text:?}"));
            self.next
        }
        fn append_children(&mut self, parent: usize, children: &[usize]) {
            self.log.push(format!("append {parent} <- {children:?}"));
        }
        fn insert_nodes_before(&mut self, _: usize, _: &[usize]) {}
        fn insert_nodes_after(&mut self, _: usize, _: &[usize]) {}
        fn replace_node_with(&mut self, _: usize, _: &[usize]) {}
        fn reparent_children(&mut self, _: usize, _: usize) {}
        fn remove_node(&mut self, _: usize) {}
        fn remove_and_drop_node(&mut self, _: usize) {}
        fn remove_and_drop_all_children(&mut self, _: usize) {}
        fn set_node_text(&mut self, _: usize, _: &str) {}
        fn set_inner_html(&mut self, _: usize, _: &str) {}
        fn set_attribute(&mut self, _: usize, _: &str, _: &str) {}
        fn clear_attribute(&mut self, _: usize, _: &str) {}
        fn set_style_property(&mut self, _: usize, _: &str, _: &str) {}
        fn child_ids(&self, _: usize) -> Vec<usize> {
            vec![]
        }
    }

    #[test]
    fn view_mounts_through_the_trait_alone() {
        let mut dom = Recorder::default();
        let mut reactor = Reactor::new();
        let view = Div::styled("color:red", vec![Box::new(Text("hi".into()))]);
        let (id, _scope) = view.mount(&mut dom, &mut reactor, 0);
        assert_eq!(id, 1);
        assert_eq!(
            dom.log,
            [
                "create <div> attrs=1",
                "append 0 <- [1]",
                "text \"hi\"",
                "append 1 <- [2]"
            ]
        );
    }
}
