use iced::widget::{button, column, container, row, scrollable, text, Column};
use iced::{Element, Length};

use crate::messages::ModelMessage;
use crate::state::{AppState, ModelInfoData, ModelStatus};
use crate::theme::{card_style, primary_button_style, secondary_button_style, DARK_PALETTE};

/// Render the models view
pub fn models_view(state: &AppState) -> Element<'_, ModelMessage> {
    let header = text("Model Hub")
        .size(24)
        .color(DARK_PALETTE.text_primary);

    let system_info_card = system_info_section(state);

    let models_list = models_section(&state.models.models, state.models.loaded_model_id.as_deref());

    let content = column![
        header,
        system_info_card,
        text("Available Models").size(16).color(DARK_PALETTE.text_primary),
        models_list,
    ]
    .spacing(16)
    .padding(24);

    scrollable(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// System information section
fn system_info_section(state: &AppState) -> Element<'_, ModelMessage> {
    let info = &state.system_info;

    let cpu_row = info_row("CPU", &info.cpu_name);
    let ram_row = info_row("RAM", &info.ram_total);
    let gpu_row = info_row("GPU", &info.gpu_name);
    let storage_row = info_row("Storage", &info.storage_available);

    let content = column![
        text("System Information").size(14).color(DARK_PALETTE.text_primary),
        cpu_row,
        ram_row,
        gpu_row,
        storage_row,
    ]
    .spacing(8)
    .padding(16);

    container(content)
        .style(card_style)
        .width(Length::Fill)
        .into()
}

/// Information row with label and value
fn info_row<'a>(label: &'a str, value: &'a str) -> Element<'a, ModelMessage> {
    row![
        text(label).size(12).color(DARK_PALETTE.text_secondary).width(80),
        text(value).size(12).color(DARK_PALETTE.text_primary),
    ]
    .spacing(12)
    .into()
}

/// Models list section
fn models_section<'a>(models: &'a [ModelInfoData], loaded_id: Option<&str>) -> Element<'a, ModelMessage> {
    if models.is_empty() {
        return container(
            column![
                text("No models found").size(14).color(DARK_PALETTE.text_secondary),
                text("Add .gguf files to ~/.clowd/models/").size(12).color(DARK_PALETTE.text_secondary),
            ]
            .spacing(8)
            .padding(24)
        )
        .style(card_style)
        .width(Length::Fill)
        .into();
    }

    let cards: Vec<Element<'_, ModelMessage>> = models
        .iter()
        .map(|model| model_card(model, loaded_id))
        .collect();

    Column::with_children(cards)
        .spacing(8)
        .width(Length::Fill)
        .into()
}

/// Individual model card
fn model_card<'a>(model: &'a ModelInfoData, loaded_id: Option<&str>) -> Element<'a, ModelMessage> {
    let is_loaded = loaded_id == Some(&model.id);

    let name = text(&model.name)
        .size(14)
        .color(DARK_PALETTE.text_primary);

    let size = text(&model.size)
        .size(12)
        .color(DARK_PALETTE.text_secondary);

    let compatibility = text(&model.compatibility)
        .size(11)
        .color(DARK_PALETTE.text_secondary);

    let is_actionable = model.status.is_actionable();

    let action_button: Element<'_, ModelMessage> = if is_loaded {
        button(
            text("Loaded")
                .size(12)
                .color(DARK_PALETTE.success)
        )
        .style(secondary_button_style)
        .padding([6, 12])
        .into()
    } else if is_actionable {
        let label = match &model.status {
            ModelStatus::Available => "Download",
            ModelStatus::Ready => "Load",
            _ => "Select",
        };
        button(
            text(label)
                .size(12)
        )
        .style(primary_button_style)
        .padding([6, 12])
        .on_press(match &model.status {
            ModelStatus::Available => ModelMessage::DownloadStarted {
                id: model.id.clone(),
            },
            ModelStatus::Ready => ModelMessage::LoadModel(model.id.clone()),
            _ => ModelMessage::SelectModel(model.id.clone()),
        })
        .into()
    } else {
        let label = match &model.status {
            ModelStatus::Downloading { progress } => format!("{:.0}%", progress * 100.0),
            ModelStatus::Loading => "Loading...".to_string(),
            ModelStatus::Loaded => "Loaded".to_string(),
            _ => "...".to_string(),
        };
        button(
            text(label)
                .size(12)
                .color(DARK_PALETTE.text_secondary)
        )
        .style(secondary_button_style)
        .padding([6, 12])
        .into()
    };

    let info_column = column![
        name,
        row![size, text(" • ").color(DARK_PALETTE.text_secondary), compatibility].spacing(4),
    ]
    .spacing(4);

    let content = row![
        info_column,
        iced::widget::horizontal_space(),
        action_button,
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center)
    .padding(12);

    container(content)
        .style(card_style)
        .width(Length::Fill)
        .into()
}
