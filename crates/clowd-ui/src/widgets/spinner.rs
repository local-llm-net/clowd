use iced::widget::{row, text};
use iced::Element;

use crate::theme::DARK_PALETTE;

/// Render a loading spinner widget
pub fn spinner<'a, Message: 'a>() -> Element<'a, Message> {
    // Placeholder - will be implemented in Phase 6
    // For now, just show loading dots
    row![
        text("●").size(8).color(DARK_PALETTE.accent),
        text("●").size(8).color(DARK_PALETTE.accent),
        text("●").size(8).color(DARK_PALETTE.accent),
    ]
    .spacing(4)
    .into()
}
