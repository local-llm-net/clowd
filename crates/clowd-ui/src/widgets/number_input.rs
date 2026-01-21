use iced::widget::{button, row, text};
use iced::Element;

use crate::theme::DARK_PALETTE;

/// Render a number input widget with +/- buttons
pub fn number_input<'a, Message: Clone + 'a>(
    value: i32,
    on_decrement: Message,
    on_increment: Message,
) -> Element<'a, Message> {
    // Placeholder - will be implemented in Phase 3
    let minus_btn = button(text("-").size(14))
        .on_press(on_decrement)
        .padding([4, 12]);

    let value_text = text(value.to_string())
        .size(14)
        .color(DARK_PALETTE.text_primary);

    let plus_btn = button(text("+").size(14))
        .on_press(on_increment)
        .padding([4, 12]);

    row![minus_btn, value_text, plus_btn]
        .spacing(8)
        .into()
}
