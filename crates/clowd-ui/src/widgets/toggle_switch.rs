use iced::widget::{button, container, row, text};
use iced::Element;

use crate::theme::DARK_PALETTE;

/// Render a toggle switch widget
pub fn toggle_switch<'a, Message: Clone + 'a>(
    is_on: bool,
    on_toggle: Message,
) -> Element<'a, Message> {
    // Placeholder - will be implemented in Phase 3
    let knob = container(text(""))
        .width(20)
        .height(20);

    let track = button(
        row![knob]
            .padding(2)
    )
    .width(44)
    .height(24)
    .on_press(on_toggle)
    .style(move |_theme, _status| iced::widget::button::Style {
        background: Some(iced::Background::Color(
            if is_on { DARK_PALETTE.accent } else { DARK_PALETTE.bg_tertiary }
        )),
        border: iced::Border {
            radius: 12.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    track.into()
}
