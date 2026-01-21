use iced::widget::{button, column, row, text};
use iced::Element;

use crate::messages::ChatMessage;
use crate::state::SessionData;
use crate::theme::DARK_PALETTE;

/// Render a session item widget
pub fn session_item(session: &SessionData) -> Element<'_, ChatMessage> {
    // Placeholder - will be implemented in Phase 5
    let info = column![
        text(&session.title).size(13).color(
            if session.is_active { DARK_PALETTE.text_primary } else { DARK_PALETTE.text_secondary }
        ),
        text(&session.updated_at).size(11).color(DARK_PALETTE.text_secondary),
    ]
    .spacing(2);

    button(row![info].padding([8, 12]))
        .on_press(ChatMessage::SelectSession(session.id.clone()))
        .into()
}
