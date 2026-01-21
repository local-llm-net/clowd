use iced::widget::{button, column, container, row, scrollable, slider, text, toggler, Column, Row};
use iced::{Element, Length};

use crate::messages::SettingsMessage;
use crate::state::{AppState, SettingsTab};
use crate::theme::{card_style, nav_button_style, primary_button_style, secondary_button_style, DARK_PALETTE};

/// Render the settings view
pub fn settings_view(state: &AppState) -> Element<'_, SettingsMessage> {
    let header = row![
        text("Settings").size(24).color(DARK_PALETTE.text_primary),
        iced::widget::horizontal_space(),
        if state.settings.has_unsaved_changes {
            row![
                button(text("Reset").size(12))
                    .style(secondary_button_style)
                    .padding([6, 12])
                    .on_press(SettingsMessage::ResetSettings),
                button(text("Save").size(12))
                    .style(primary_button_style)
                    .padding([6, 12])
                    .on_press(SettingsMessage::SaveSettings),
            ]
            .spacing(8)
        } else {
            row![]
        },
    ]
    .spacing(16)
    .align_y(iced::Alignment::Center);

    let tabs = tabs_bar(state.settings.current_tab);

    let tab_content: Element<'_, SettingsMessage> = match state.settings.current_tab {
        SettingsTab::Inference => inference_tab(&state.settings.data),
        SettingsTab::Models => models_tab(&state.settings.data, state.embedding_model_loaded),
        SettingsTab::Storage => storage_tab(&state.settings.data),
        SettingsTab::Chunking => chunking_tab(&state.settings.data),
        SettingsTab::Retrieval => retrieval_tab(&state.settings.data),
        SettingsTab::Api => api_tab(&state.settings.data),
        SettingsTab::Appearance => appearance_tab(&state.settings.data),
    };

    let content = column![
        header,
        tabs,
        scrollable(tab_content).height(Length::Fill),
    ]
    .spacing(16)
    .padding(24);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Tabs bar
fn tabs_bar(current: SettingsTab) -> Element<'static, SettingsMessage> {
    let tabs: Vec<Element<'_, SettingsMessage>> = SettingsTab::all()
        .iter()
        .map(|tab| {
            let is_active = *tab == current;
            button(text(tab.display_name()).size(13))
                .style(nav_button_style(is_active))
                .padding([8, 16])
                .on_press(SettingsMessage::SelectTab(*tab))
                .into()
        })
        .collect();

    Row::with_children(tabs)
        .spacing(4)
        .into()
}

/// Inference settings tab
fn inference_tab(data: &crate::state::SettingsData) -> Element<'_, SettingsMessage> {
    let content = column![
        setting_section("Hardware", column![
            toggle_setting("Use GPU", data.prefer_gpu, SettingsMessage::PreferGpuChanged),
            toggle_setting("Memory-map model", data.use_mmap, SettingsMessage::UseMmapChanged),
            slider_setting("Threads", data.n_threads, 1..=32, SettingsMessage::ThreadsChanged),
        ]),
        setting_section("Generation", column![
            slider_setting("Context Size", data.default_context_size, 512..=16384, SettingsMessage::ContextSizeChanged),
            slider_setting("Max Tokens", data.max_tokens, 64..=4096, SettingsMessage::MaxTokensChanged),
            slider_setting("Batch Size", data.batch_size, 64..=2048, SettingsMessage::BatchSizeChanged),
        ]),
        setting_section("Sampling", column![
            float_slider_setting("Temperature", data.temperature, 0.0..=2.0, |v| SettingsMessage::TemperatureChanged(v)),
            float_slider_setting("Top P", data.top_p, 0.0..=1.0, |v| SettingsMessage::TopPChanged(v)),
            slider_setting("Top K", data.top_k, 1..=100, SettingsMessage::TopKChanged),
        ]),
    ]
    .spacing(16);

    content.into()
}

/// Models settings tab
fn models_tab(data: &crate::state::SettingsData, embedding_loaded: bool) -> Element<'_, SettingsMessage> {
    let embedding_status = if embedding_loaded {
        row![
            text("Loaded").size(12).color(DARK_PALETTE.success),
            container(text("")).width(8).height(8).style(move |_| container::Style {
                background: Some(iced::Background::Color(DARK_PALETTE.success)),
                border: iced::Border { radius: 4.0.into(), ..Default::default() },
                ..Default::default()
            }),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
    } else {
        row![
            text("Not loaded").size(12).color(DARK_PALETTE.text_secondary),
            container(text("")).width(8).height(8).style(move |_| container::Style {
                background: Some(iced::Background::Color(DARK_PALETTE.text_secondary)),
                border: iced::Border { radius: 4.0.into(), ..Default::default() },
                ..Default::default()
            }),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
    };

    let content = column![
        setting_section("Embedding Model", column![
            info_row("Model ID", &data.embedding_model_id),
            row![
                text("Status").size(13).color(DARK_PALETTE.text_secondary).width(200),
                embedding_status,
            ]
            .spacing(12),
            toggle_setting("Auto-download on first run", data.auto_download_embedding_model, SettingsMessage::AutoDownloadEmbeddingChanged),
        ]),
        setting_section("Custom Model", column![
            info_row_note("Custom Path", if data.embedding_model_custom_path.is_empty() { "(not set)" } else { &data.embedding_model_custom_path }, "Overrides catalog model if set"),
        ]),
        setting_section("Available Models", column![
            info_row("snowflake-arctic-embed-xs", "22M params, 384 dims, ~45MB (Default)"),
            info_row("nomic-embed-text", "137M params, 768 dims, ~200MB"),
        ]),
    ]
    .spacing(16);

    content.into()
}

/// Storage settings tab
fn storage_tab(data: &crate::state::SettingsData) -> Element<'_, SettingsMessage> {
    let content = column![
        setting_section("Paths", column![
            info_row("Data Directory", &data.data_dir),
            info_row("Models Directory", &data.models_dir),
        ]),
        setting_section("Database Files", column![
            info_row("SQLite Database", &data.sqlite_filename),
            info_row("DuckDB Vectors", &data.duckdb_filename),
        ]),
    ]
    .spacing(16);

    content.into()
}

/// Chunking settings tab
fn chunking_tab(data: &crate::state::SettingsData) -> Element<'_, SettingsMessage> {
    let content = column![
        setting_section("Document Chunking", column![
            slider_setting("Chunk Size", data.chunk_size, 128..=2048, SettingsMessage::ChunkSizeChanged),
            slider_setting("Chunk Overlap", data.chunk_overlap, 0..=512, SettingsMessage::ChunkOverlapChanged),
            slider_setting("Min Chunk Size", data.min_chunk_size, 32..=512, SettingsMessage::MinChunkSizeChanged),
        ]),
    ]
    .spacing(16);

    content.into()
}

/// Retrieval settings tab
fn retrieval_tab(data: &crate::state::SettingsData) -> Element<'_, SettingsMessage> {
    let content = column![
        setting_section("Search Weights", column![
            float_slider_setting("Keyword Weight", data.keyword_weight, 0.0..=1.0, |v| SettingsMessage::KeywordWeightChanged(v)),
            float_slider_setting("Semantic Weight", data.semantic_weight, 0.0..=1.0, |v| SettingsMessage::SemanticWeightChanged(v)),
        ]),
        setting_section("Retrieval Parameters", column![
            slider_setting("Top K Results", data.retrieval_top_k, 1..=20, SettingsMessage::RetrievalTopKChanged),
            float_slider_setting("RRF K", data.rrf_k, 1.0..=100.0, |v| SettingsMessage::RrfKChanged(v)),
        ]),
    ]
    .spacing(16);

    content.into()
}

/// API settings tab
fn api_tab(data: &crate::state::SettingsData) -> Element<'_, SettingsMessage> {
    let content = column![
        setting_section("OpenAI-Compatible API", column![
            toggle_setting("Enable API Server", data.api_enabled, SettingsMessage::ApiEnabledChanged),
            slider_setting("Port", data.api_port, 1024..=65535, SettingsMessage::ApiPortChanged),
            info_row("Host", &data.api_host),
        ]),
    ]
    .spacing(16);

    content.into()
}

/// Appearance settings tab
fn appearance_tab(data: &crate::state::SettingsData) -> Element<'_, SettingsMessage> {
    let content = column![
        setting_section("Theme", column![
            info_row("Current Theme", &data.theme),
        ]),
        setting_section("Text", column![
            slider_setting("Font Size", data.font_size, 10..=24, SettingsMessage::FontSizeChanged),
        ]),
    ]
    .spacing(16);

    content.into()
}

/// Setting section with title
fn setting_section<'a>(title: &'a str, content: Column<'a, SettingsMessage>) -> Element<'a, SettingsMessage> {
    let inner = column![
        text(title).size(14).color(DARK_PALETTE.text_primary),
        content.spacing(8),
    ]
    .spacing(12)
    .padding(16);

    container(inner)
        .style(card_style)
        .width(Length::Fill)
        .into()
}

/// Toggle setting row
fn toggle_setting<'a>(
    label: &'a str,
    value: bool,
    on_toggle: impl Fn(bool) -> SettingsMessage + 'a,
) -> Element<'a, SettingsMessage> {
    row![
        text(label).size(13).color(DARK_PALETTE.text_secondary).width(200),
        toggler(value)
            .on_toggle(on_toggle)
            .size(18),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center)
    .into()
}

/// Slider setting row for integers
fn slider_setting<'a>(
    label: &'a str,
    value: i32,
    range: std::ops::RangeInclusive<i32>,
    on_change: impl Fn(i32) -> SettingsMessage + 'a,
) -> Element<'a, SettingsMessage> {
    row![
        text(label).size(13).color(DARK_PALETTE.text_secondary).width(200),
        slider(range, value, on_change).width(200),
        text(format!("{}", value)).size(12).color(DARK_PALETTE.text_primary).width(60),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center)
    .into()
}

/// Slider setting row for floats
fn float_slider_setting<'a>(
    label: &'a str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    on_change: impl Fn(f32) -> SettingsMessage + 'a,
) -> Element<'a, SettingsMessage> {
    row![
        text(label).size(13).color(DARK_PALETTE.text_secondary).width(200),
        slider(range, value, on_change).width(200),
        text(format!("{:.2}", value)).size(12).color(DARK_PALETTE.text_primary).width(60),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center)
    .into()
}

/// Info row (read-only)
fn info_row<'a>(label: &'a str, value: &'a str) -> Element<'a, SettingsMessage> {
    row![
        text(label).size(13).color(DARK_PALETTE.text_secondary).width(200),
        text(value).size(13).color(DARK_PALETTE.text_primary),
    ]
    .spacing(12)
    .into()
}

/// Info row with note (read-only)
fn info_row_note<'a>(label: &'a str, value: &'a str, note: &'a str) -> Element<'a, SettingsMessage> {
    column![
        row![
            text(label).size(13).color(DARK_PALETTE.text_secondary).width(200),
            text(value).size(13).color(DARK_PALETTE.text_primary),
        ]
        .spacing(12),
        text(note).size(11).color(DARK_PALETTE.text_secondary),
    ]
    .spacing(4)
    .into()
}
