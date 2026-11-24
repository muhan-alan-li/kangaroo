//! The app-owned scale for the values the GPUI scale helpers do not name.
//!
//! GPUI's `gap_3`, `p_4`, `text_sm` and friends already resolve against one rem
//! (the theme's base font size). The outliers are literal `px(...)` calls:
//! a field width, an icon stroke, a custom type size. They are collected here
//! as fractions of that same rem, so changing the base font zooms the whole
//! form instead of leaving fixed frames around larger labels.
//!
//! The fractions are chosen so that the default 14px base reproduces the
//! values the window was drawn with. They are relationships, not permissions
//! to scatter literals again.

use gpui::{Pixels, Rems, px, rems};
use gpui_component::ActiveTheme as _;

/// `value` in pixels at the default 14px base font, expressed in rem. Use this
/// for a one-off dimension; repeated values get a named function below.
pub const fn rem(value: f32) -> Rems {
    rems(value / 14.0)
}

const fn at_base(value: f32) -> Rems {
    rem(value)
}

/// The same value as a concrete pixel size, for APIs that take `Pixels`
/// (icon glyphs and a textarea whose height follows its content).
pub fn pixels(cx: &gpui::App, value: f32) -> Pixels {
    px(value * cx.theme().font_size.as_f32() / 14.0)
}

/// An icon sized to the label beside it.
pub fn icon(cx: &gpui::App, value: f32) -> Pixels {
    pixels(cx, value)
}

/// Type sizes used by the setup and profile forms.
pub mod type_size {
    use super::*;

    /// Eyebrows, counts, progress captions.
    pub const fn eyebrow() -> Rems {
        at_base(10.5)
    }

    /// Field hints, labels and inline help.
    pub const fn caption() -> Rems {
        at_base(11.5)
    }

    /// Checkbox labels and summary values.
    pub const fn body() -> Rems {
        at_base(12.0)
    }

    /// The page and step headings.
    pub const fn heading() -> Rems {
        at_base(20.0)
    }

    /// The wordmark in the title bar.
    pub const fn wordmark() -> Rems {
        at_base(15.0)
    }
}

/// Layout dimensions that are not one of the standard scale steps.
pub mod layout {
    use super::*;

    /// The fixed footprint of the onboarding card. It is the same on every
    /// step, so advancing never resizes the box or the progress bar above it.
    pub const fn wizard_width() -> Rems {
        at_base(640.0)
    }

    pub const fn wizard_height() -> Rems {
        at_base(560.0)
    }

    /// A normal text field in the setup form, kept narrower than the fixed card.
    pub const fn field_input() -> Rems {
        at_base(320.0)
    }

    /// A single-select kind card in the Roles step. Three fit the card's width.
    pub const fn kind_card() -> Rems {
        at_base(180.0)
    }

    /// Every Roles card has this height, so a long label cannot make one taller.
    pub const fn kind_card_height() -> Rems {
        at_base(38.0)
    }

    pub const fn short_input() -> Rems {
        at_base(96.0)
    }

    pub const fn amount_input() -> Rems {
        at_base(160.0)
    }

    pub const fn summary_label() -> Rems {
        at_base(128.0)
    }

    pub const fn step_height() -> Rems {
        at_base(30.0)
    }

    pub const fn progress_bar() -> Rems {
        at_base(3.0)
    }
}
