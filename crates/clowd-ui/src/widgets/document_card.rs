use iced::widget::{button, column, container, row, text};
use iced::Element;

use crate::messages::DocumentMessage;
use crate::state::DocumentData;
use crate::theme::DARK_PALETTE;

/// Render a document card widget
pub fn document_card(doc: &DocumentData) -> Element<'_, DocumentMessage> {
    // Placeholder - will be implemented in Phase 4
    let format_icon = text(match doc.format.as_str() {
        "pdf" => "PDF",
        "docx" => "DOC",
        "txt" => "TXT",
        "md" => "MD",
        "html" => "HTM",
        _ => "?",
    })
    .size(11)
    .color(iced::Color::WHITE);

    let info = column![
        text(&doc.title).size(14).color(DARK_PALETTE.text_primary),
        row![
            text(&doc.size).size(12).color(DARK_PALETTE.text_secondary),
            text("•").size(12).color(DARK_PALETTE.text_secondary),
            text(format!("{} chunks", doc.chunks)).size(12).color(DARK_PALETTE.text_secondary),
        ].spacing(8),
    ]
    .spacing(4);

    let delete_btn = button(text("×").size(16))
        .on_press(DocumentMessage::DeleteDocument(doc.id.clone()))
        .padding([4, 8]);

    row![
        container(format_icon).width(40).height(40),
        info,
        delete_btn,
    ]
    .spacing(12)
    .into()
}
