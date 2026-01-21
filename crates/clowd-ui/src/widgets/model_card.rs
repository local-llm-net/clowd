use iced::widget::{button, column, row, text};
use iced::Element;

use crate::messages::ModelMessage;
use crate::state::ModelInfoData;
use crate::theme::DARK_PALETTE;

/// Render a model card widget
pub fn model_card(model: &ModelInfoData) -> Element<'_, ModelMessage> {
    // Placeholder - will be implemented in Phase 2
    let info = column![
        text(&model.name).size(14).color(DARK_PALETTE.text_primary),
        row![
            text(&model.size).size(12).color(DARK_PALETTE.text_secondary),
            text("•").size(12).color(DARK_PALETTE.text_secondary),
            text(&model.compatibility).size(12).color(
                match model.compatibility.as_str() {
                    "Runs well" => DARK_PALETTE.success,
                    "May be slow" => DARK_PALETTE.warning,
                    _ => DARK_PALETTE.error,
                }
            ),
        ].spacing(8),
    ]
    .spacing(4);

    let action_btn = button(text(model.status.display_text()).size(13))
        .on_press_maybe(
            model.status.is_actionable().then(|| ModelMessage::SelectModel(model.id.clone()))
        )
        .padding([6, 16]);

    row![info, action_btn]
        .spacing(12)
        .into()
}
