//! Ícones próprios, em traço de 24 × 24.

use gpui::{px, svg, Styled, Svg};

#[derive(Clone, Copy)]
pub enum Icon {
    Logo,
    Keyboard,
    Gear,
    Help,
    Sliders,
    Profiles,
    Actuation,
    Rapid,
    Light,
    Remap,
    Advanced,
    Gamepad,
    Switch,
    Undo,
    Redo,
    Check,
    Close,
    Info,
    Search,
    Down,
    Right,
    Pointer,
    Bottom,
}

impl Icon {
    fn body(self) -> &'static str {
        match self {
            Icon::Logo => {
                r#"<rect x="1.5" y="5" width="21" height="14" rx="2.5"/><path d="M4.5 9.5h4M6.5 9.5V15M10 9.5h3.7L11.6 15M19.3 9.5h-3v2.3h1.3a1.6 1.6 0 0 1 0 3.2h-1.6"/>"#
            }
            Icon::Keyboard => {
                r#"<rect x="2.5" y="6" width="19" height="12" rx="2"/><path d="M6 10h.01M9 10h.01M12 10h.01M15 10h.01M18 10h.01M7.5 14h9"/>"#
            }
            Icon::Gear => {
                r#"<circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="6.5"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M18.7 5.3l-2.1 2.1M7.4 16.6l-2.1 2.1"/>"#
            }
            Icon::Help => {
                r#"<circle cx="12" cy="12" r="9"/><path d="M9.5 9.5a2.5 2.5 0 1 1 3.6 2.2c-.7.4-1.1.9-1.1 1.8M12 16.8h.01"/>"#
            }
            Icon::Sliders => {
                r#"<path d="M4 7h9M17 7h3M4 12h3M11 12h9M4 17h9M17 17h3"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="12" r="2"/><circle cx="15" cy="17" r="2"/>"#
            }
            Icon::Profiles => {
                r#"<rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><path d="M16.75 13.5V20M13.5 16.75H20"/>"#
            }
            Icon::Actuation => r#"<path d="M5 4h14M5 20h14M12 7v10M9.5 9.5 12 7l2.5 2.5M9.5 14.5 12 17l2.5-2.5"/>"#,
            Icon::Rapid => {
                r#"<path d="M7 20V8a2.5 2.5 0 0 1 5 0v8a2.5 2.5 0 0 0 5 0V4M4.5 17.5 7 20l2.5-2.5M14.5 6.5 17 4l2.5 2.5"/>"#
            }
            Icon::Light => r#"<path d="M8 17a4 4 0 0 1 8 0M4 20h16M12 4v4M4.5 8.5l2.5 2.5M19.5 8.5 17 11"/>"#,
            Icon::Remap => {
                r#"<rect x="4" y="10" width="16" height="10" rx="2"/><path d="M8 14h.01M12 14h.01M16 14h.01M9 17h6M7 7h9M13.5 4.5 16 7l-2.5 2.5"/>"#
            }
            Icon::Advanced => {
                r#"<rect x="4" y="4" width="16" height="16" rx="2.5"/><path d="M8 15.5h8M9 11.5 12 8.5l3 3"/>"#
            }
            Icon::Gamepad => {
                r#"<path d="M7.5 7h9a4.5 4.5 0 0 1 4.4 5.4l-.8 3.6a2.3 2.3 0 0 1-4 1L14.500 15h-5l-1.600 2a2.300 2.300 0 0 1-4-1l-.8-3.600A4.500 4.500 0 0 1 7.500 7zM7 11h3M8.500 9.500v3M15.500 11h.01M17.500 12.500h.01"/>"#
            }
            Icon::Switch => {
                r#"<rect x="4" y="9" width="16" height="11" rx="2"/><path d="M8 9V6.500A1.500 1.500 0 0 1 9.500 5h5A1.500 1.500 0 0 1 16 6.500V9M12 12.500v4M10 14.500h4"/>"#
            }
            Icon::Undo => r#"<path d="M4 9h10a5 5 0 0 1 0 10h-3M8 5 4 9l4 4"/>"#,
            Icon::Redo => r#"<path d="M20 9H10a5 5 0 0 0 0 10h3M16 5l4 4-4 4"/>"#,
            Icon::Check => r#"<path d="m5.500 12.500 4 4 9-9"/>"#,
            Icon::Close => r#"<path d="m7 7 10 10M17 7 7 17"/>"#,
            Icon::Info => r#"<path d="M12 11v6M12 7.200h.01"/>"#,
            Icon::Search => r#"<circle cx="10.500" cy="10.500" r="6"/><path d="m15 15 5 5"/>"#,
            Icon::Down => r#"<path d="m6 9 6 6 6-6"/>"#,
            Icon::Right => r#"<path d="M4 12h15M13 6l6 6-6 6"/>"#,
            Icon::Pointer => r#"<path d="M17 5v14L7 12z" fill="black"/>"#,
            Icon::Bottom => r#"<path d="M12 3v11M8 10l4 4 4-4M5 20h14"/>"#,
        }
    }

    /// A cor vem de `text_color`.
    pub fn view(self, size: f32) -> Svg {
        let data = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
            self.body()
        );
        svg().data(data.as_bytes()).size(px(size)).flex_none()
    }
}
