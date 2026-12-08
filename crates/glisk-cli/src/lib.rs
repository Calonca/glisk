//! glisk CLI library wrapper: re-exports `glisk-core` plus HTML and package library modules.

pub use glisk_core::*;

pub mod html;
pub mod library;

/// The web: the markup alone (`glisk html` adds the style and, for state, the script).
pub struct HtmlBody;
impl Target for HtmlBody {
    fn render(&self, tree: &bind::Node, _: f64, _: f64) -> String {
        html::body(tree)
    }
}

pub fn target(name: &str) -> Option<Box<dyn Target>> {
    match name {
        "html-body" => Some(Box::new(HtmlBody)),
        other => glisk_core::target(other),
    }
}
