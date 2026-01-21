use iced::widget::{button, column, container, row, text, vertical_space, Column};
use iced::{Element, Font, Length};

use crate::messages::Message;
use crate::state::{AppState, LiveStats, SessionData, View};
use crate::theme::{nav_button_style, sidebar_style, DARK_PALETTE};

/// Nerd Font icon characters
mod icons {
    pub const CLOUD: &str = "\u{f0c2}";      //
    pub const CHAT: &str = "\u{f086}";       //
    pub const FILE: &str = "\u{f0f6}";       //
    pub const CUBE: &str = "\u{f1b2}";       //
    pub const COG: &str = "\u{f013}";        //
}

/// Font for Nerd Font icons
const NERD_FONT: Font = Font::with_name("JetBrainsMono Nerd Font");

/// Render the sidebar view
pub fn sidebar_view(state: &AppState) -> Element<'_, Message> {
    let logo = row![
        container(
            text(icons::CLOUD)
                .size(16)
                .font(NERD_FONT)
                .color(DARK_PALETTE.accent)
        )
        .width(28)
        .height(28)
        .center_x(28)
        .center_y(28)
        .style(|_| container::Style {
            background: Some(iced::Background::Color(DARK_PALETTE.bg_tertiary)),
            border: iced::Border {
                radius: 6.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }),
        text("clowd").size(18).color(DARK_PALETTE.text_primary),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center);

    let nav_items = column![
        nav_button("Chat", icons::CHAT, state.current_view == View::Chat, View::Chat),
        nav_button("Documents", icons::FILE, state.current_view == View::Documents, View::Documents),
        nav_button("Models", icons::CUBE, state.current_view == View::Models, View::Models),
        nav_button("Settings", icons::COG, state.current_view == View::Settings, View::Settings),
    ]
    .spacing(4);

    let status_bar = status_bar_widget(&state.live_stats, state.model_loaded, state.embedding_model_loaded, &state.status_text);

    let content = column![
        logo,
        vertical_space().height(20),
        nav_items,
        vertical_space().height(Length::Fill),
        status_bar,
    ]
    .padding(16)
    .spacing(4);

    container(content)
        .width(220)
        .height(Length::Fill)
        .style(sidebar_style)
        .into()
}

fn nav_button<'a>(label: &'a str, icon: &'a str, active: bool, view: View) -> Element<'a, Message> {
    button(
        row![
            text(icon).size(16).font(NERD_FONT),
            text(label).size(14),
        ]
        .spacing(10)
    )
    .width(Length::Fill)
    .padding([8, 12])
    .style(nav_button_style(active))
    .on_press(Message::Navigate(view))
    .into()
}

fn status_bar_widget<'a>(stats: &'a LiveStats, model_loaded: bool, embedding_loaded: bool, status_text: &'a str) -> Element<'a, Message> {
    let status_indicator = row![
        container(text(""))
            .width(8)
            .height(8)
            .style(move |_| container::Style {
                background: Some(iced::Background::Color(
                    if model_loaded { DARK_PALETTE.success } else { DARK_PALETTE.text_secondary }
                )),
                border: iced::Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        text(status_text).size(12).color(DARK_PALETTE.text_secondary),
    ]
    .spacing(8);

    let embed_status = row![
        text("Embed").size(11).color(DARK_PALETTE.text_secondary).width(40),
        text(if embedding_loaded { "Ready" } else { "N/A" })
            .size(11)
            .color(if embedding_loaded { DARK_PALETTE.success } else { DARK_PALETTE.text_secondary }),
    ]
    .spacing(8);

    let cpu_row = row![
        text("CPU").size(11).color(DARK_PALETTE.text_secondary).width(40),
        text(&stats.cpu_usage).size(11).color(DARK_PALETTE.text_primary),
    ]
    .spacing(8);

    let ram_row = row![
        text("RAM").size(11).color(DARK_PALETTE.text_secondary).width(40),
        text(&stats.ram_usage).size(11).color(DARK_PALETTE.text_primary),
    ]
    .spacing(8);

    let disk_row = row![
        text("Disk").size(11).color(DARK_PALETTE.text_secondary).width(40),
        text(&stats.storage_free).size(11).color(DARK_PALETTE.text_primary),
    ]
    .spacing(8);

    column![
        status_indicator,
        embed_status,
        cpu_row,
        ram_row,
        disk_row,
    ]
    .spacing(4)
    .into()
}
