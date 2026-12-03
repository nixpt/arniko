//! Engine backends: the launch seam and the bliss implementation.
//!
//! [`Backend`] is what an engine provides to start a native window.
//! [`ReactiveBackend`] adds the reactive launch path, whose renderer hook is
//! engine-specific and so is an associated type. [`BlissBackend`] is the
//! only implementation today; the DOM write side is [`crate::dom::DomWrite`],
//! which this module implements for bliss's `DocumentMutator`.

use crate::dom::{Attr, AttrName, DomRect, DomWrite};

use bliss::dom::{Attribute, DocumentMutator, LocalName, QualName, ns};

fn html_name(tag: &str) -> QualName {
    QualName::new(None, ns!(html), LocalName::from(tag))
}

fn attr_name(name: &str) -> QualName {
    QualName::new(None, ns!(), LocalName::from(name))
}

impl AttrName for QualName {
    fn attr_local_name(&self) -> &str {
        &self.local
    }
}

impl DomWrite for DocumentMutator<'_> {
    fn create_element(&mut self, tag: &str, attrs: &[Attr]) -> usize {
        let attrs = attrs
            .iter()
            .map(|(name, value)| Attribute {
                name: attr_name(name),
                value: value.clone(),
            })
            .collect();
        DocumentMutator::create_element(self, html_name(tag), attrs)
    }

    fn create_text_node(&mut self, text: &str) -> usize {
        DocumentMutator::create_text_node(self, text)
    }

    fn append_children(&mut self, parent: usize, children: &[usize]) {
        DocumentMutator::append_children(self, parent, children);
    }

    fn insert_nodes_before(&mut self, anchor: usize, nodes: &[usize]) {
        DocumentMutator::insert_nodes_before(self, anchor, nodes);
    }

    fn insert_nodes_after(&mut self, anchor: usize, nodes: &[usize]) {
        DocumentMutator::insert_nodes_after(self, anchor, nodes);
    }

    fn replace_node_with(&mut self, anchor: usize, nodes: &[usize]) {
        DocumentMutator::replace_node_with(self, anchor, nodes);
    }

    fn reparent_children(&mut self, old_parent: usize, new_parent: usize) {
        DocumentMutator::reparent_children(self, old_parent, new_parent);
    }

    fn remove_node(&mut self, node: usize) {
        DocumentMutator::remove_node(self, node);
    }

    fn remove_and_drop_node(&mut self, node: usize) {
        let _ = DocumentMutator::remove_and_drop_node(self, node);
    }

    fn remove_and_drop_all_children(&mut self, node: usize) {
        DocumentMutator::remove_and_drop_all_children(self, node);
    }

    fn set_node_text(&mut self, node: usize, text: &str) {
        DocumentMutator::set_node_text(self, node, text);
    }

    fn set_inner_html(&mut self, node: usize, html: &str) {
        DocumentMutator::set_inner_html(self, node, html);
    }

    fn set_attribute(&mut self, node: usize, name: &str, value: &str) {
        DocumentMutator::set_attribute(self, node, attr_name(name), value);
    }

    fn clear_attribute(&mut self, node: usize, name: &str) {
        DocumentMutator::clear_attribute(self, node, attr_name(name));
    }

    fn set_style_property(&mut self, node: usize, name: &str, value: &str) {
        DocumentMutator::set_style_property(self, node, name, value);
    }

    fn child_ids(&self, node: usize) -> Vec<usize> {
        DocumentMutator::child_ids(self, node)
    }

    fn client_rect(&self, node: usize) -> Option<DomRect> {
        self.doc.get_client_bounding_rect(node).map(|r| DomRect {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        })
    }
}

/// An engine that can open a native window.
pub trait Backend {
    /// Open a window showing a static HTML document and run until it closes.
    fn launch_static_html(&self, html: &str);
}

/// The bliss engine (stylo, taffy, vello fork).
#[derive(Clone, Copy, Debug, Default)]
pub struct BlissBackend;

impl Backend for BlissBackend {
    fn launch_static_html(&self, html: &str) {
        bliss::launch_static_html(html);
    }
}

/// Setup closure for a reactive launch: the document, the reactor, the event
/// router, the root node id, the runtime (for waking the loop) and the
/// scene scheduler.
#[cfg(feature = "reactive")]
pub type ReactiveSetup<'a> = Box<
    dyn FnOnce(
            &mut dyn DomWrite,
            &mut crate::reactive::Reactor,
            &mut crate::reactive::EventRouter,
            usize,
            &crate::reactive::ReactiveRuntime,
            &crate::mustang::SceneScheduler,
        ) + 'a,
>;

/// Renderer configuration closure for a reactive launch.
#[cfg(feature = "reactive")]
pub type RendererConfig<'a, R> = Box<dyn FnOnce(&mut R, &crate::mustang::SceneScheduler) + 'a>;

/// A [`Backend`] that can also run a reactive application.
#[cfg(feature = "reactive")]
pub trait ReactiveBackend: Backend {
    /// The engine's renderer handle, given to `configure_renderer` before the
    /// event loop starts (for scene-effect hooks).
    type Renderer;

    /// Build the document, run `setup`, then drive the event loop.
    fn run_reactive<'a>(
        self,
        setup: ReactiveSetup<'a>,
        configure_renderer: RendererConfig<'a, Self::Renderer>,
    );
}
