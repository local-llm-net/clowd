use iced::widget::{column, container, row, text};
use iced::Element;

use crate::messages::ChatMessage;
use crate::state::ChatMessageData;
use crate::theme::DARK_PALETTE;

/// Render a chat message widget
pub fn chat_message_widget(msg: &ChatMessageData) -> Element<'_, ChatMessage> {
    // Placeholder - will be implemented in Phase 5
    let avatar = text(if msg.is_user { "👤" } else { "🤖" }).size(20);
    let name = text(if msg.is_user { "You" } else { "Assistant" })
        .size(13)
        .color(DARK_PALETTE.text_secondary);
    let content = text(&msg.content)
        .size(14)
        .color(DARK_PALETTE.text_primary);

    let message = column![name, content].spacing(4);

    row![avatar, message]
        .spacing(12)
        .into()
}
