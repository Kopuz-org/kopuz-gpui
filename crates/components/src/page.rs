//! The frame every page is set in.

use gpui_kit::component::v_flex;
use gpui_kit::{Div, Styled as _};

use crate::style;

/// A page's column: the shared side inset and `pt-8`; the page adds what follows.
pub fn page() -> Div {
    v_flex().size_full().px(style::page_inset()).pt_8()
}
