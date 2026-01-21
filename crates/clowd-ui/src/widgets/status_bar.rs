use iced::widget::{column, row, text};
use iced::Element;

use crate::messages::Message;
use crate::state::LiveStats;
use crate::theme::DARK_PALETTE;

/// Render the status bar widget
pub fn status_bar<'a>(stats: &'a LiveStats, model_loaded: bool, status_text: &'a str) -> Element<'a, Message> {
    let status_row = row![
        text(if model_loaded { "●" } else { "○" })
            .size(10)
            .color(if model_loaded { DARK_PALETTE.success } else { DARK_PALETTE.text_secondary }),
        text(status_text).size(12).color(DARK_PALETTE.text_secondary),
    ]
    .spacing(8);

    let cpu_row = row![
        text("CPU").size(11).color(DARK_PALETTE.text_secondary),
        text(&stats.cpu_usage).size(11).color(DARK_PALETTE.text_primary),
    ]
    .spacing(8);

    let ram_row = row![
        text("RAM").size(11).color(DARK_PALETTE.text_secondary),
        text(&stats.ram_usage).size(11).color(DARK_PALETTE.text_primary),
    ]
    .spacing(8);

    let disk_row = row![
        text("Disk").size(11).color(DARK_PALETTE.text_secondary),
        text(&stats.storage_free).size(11).color(DARK_PALETTE.text_primary),
    ]
    .spacing(8);

    column![status_row, cpu_row, ram_row, disk_row]
        .spacing(4)
        .into()
}
