use iced::widget::{row, slider, text};
use iced::Element;

use crate::theme::DARK_PALETTE;

/// Render a settings slider widget
pub fn settings_slider<'a, Message: Clone + 'a>(
    value: f32,
    min: f32,
    max: f32,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    // Placeholder - will be implemented in Phase 3
    let slider_widget = slider(min..=max, value, on_change)
        .width(200);

    let value_text = text(format!("{:.2}", value))
        .size(13)
        .color(DARK_PALETTE.text_primary);

    row![slider_widget, value_text]
        .spacing(12)
        .into()
}
