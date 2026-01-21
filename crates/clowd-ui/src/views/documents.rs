use iced::widget::{button, column, container, row, scrollable, text, text_input, Column};
use iced::{Element, Length};

use crate::messages::{DocumentMessage, MatchType, SearchResultData};
use crate::state::{AppState, ChunkData, DocumentData, DocumentStatus};
use crate::theme::{card_style, primary_button_style, secondary_button_style, text_input_style, DARK_PALETTE};

/// Render the documents view
pub fn documents_view(state: &AppState) -> Element<'_, DocumentMessage> {
    // Show detail view if a document is selected
    if state.documents.show_detail_view {
        if let Some(doc_id) = &state.documents.selected_document_id {
            if let Some(doc) = state.documents.documents.iter().find(|d| &d.id == doc_id) {
                return document_detail_view(doc, &state.documents.selected_document_chunks);
            }
        }
    }

    let header = row![
        text("Documents").size(24).color(DARK_PALETTE.text_primary),
        iced::widget::horizontal_space(),
        // Show embedding status indicator
        embedding_status_badge(state.embedding_model_loaded),
        button(
            row![
                text("+").size(14),
                text("Add").size(13),
            ]
            .spacing(4)
        )
        .style(primary_button_style)
        .padding([8, 16])
        .on_press(DocumentMessage::AddDocument),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);

    // Enhanced search bar with Search button
    let search_bar = row![
        text_input("Search documents...", &state.documents.search_query)
            .on_input(DocumentMessage::SearchChanged)
            .on_submit(DocumentMessage::Search)
            .style(text_input_style)
            .padding(10)
            .width(Length::FillPortion(5)),
        search_button(state.documents.is_searching),
    ]
    .spacing(8);

    // Conditionally show search results or document list
    let main_content = if !state.documents.search_results.is_empty() {
        search_results_section(state)
    } else {
        column![
            stats_section(state),
            scrollable(documents_section(state)).height(Length::Fill),
        ]
        .spacing(12)
        .into()
    };

    let content = column![
        header,
        search_bar,
        main_content,
    ]
    .spacing(16)
    .padding(24);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Badge showing embedding model status
fn embedding_status_badge<'a>(loaded: bool) -> Element<'a, DocumentMessage> {
    let (label, color) = if loaded {
        ("Semantic", DARK_PALETTE.success)
    } else {
        ("Keyword", DARK_PALETTE.text_secondary)
    };

    container(
        text(label).size(10).color(color)
    )
    .padding([4, 8])
    .style(|_| container::Style {
        background: Some(iced::Background::Color(DARK_PALETTE.bg_tertiary)),
        border: iced::Border {
            radius: 4.0.into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .into()
}

/// Search button with loading indicator
fn search_button<'a>(is_searching: bool) -> Element<'a, DocumentMessage> {
    if is_searching {
        button(text("...").size(13))
            .style(secondary_button_style)
            .padding([10, 16])
            .into()
    } else {
        button(text("Search").size(13))
            .style(primary_button_style)
            .padding([10, 16])
            .on_press(DocumentMessage::Search)
            .into()
    }
}

/// Display search results with clear button
fn search_results_section<'a>(state: &'a AppState) -> Element<'a, DocumentMessage> {
    let results_count = state.documents.search_results.len();

    // Header with result count and clear button
    let header = row![
        text(format!("{} search results", results_count))
            .size(14)
            .color(DARK_PALETTE.text_primary),
        iced::widget::horizontal_space(),
        button(
            row![
                text("X").size(12),
                text("Clear").size(12),
            ]
            .spacing(4)
        )
        .style(secondary_button_style)
        .padding([6, 12])
        .on_press(DocumentMessage::ClearSearch),
    ]
    .align_y(iced::Alignment::Center);

    // Build result cards
    let result_cards: Vec<Element<'a, DocumentMessage>> = state.documents.search_results
        .iter()
        .enumerate()
        .map(|(i, result)| search_result_card(result, i + 1))
        .collect();

    let results_list: Element<'a, DocumentMessage> = if result_cards.is_empty() {
        container(
            text("No results found").size(14).color(DARK_PALETTE.text_secondary)
        )
        .padding(24)
        .center_x(Length::Fill)
        .into()
    } else {
        Column::with_children(result_cards)
            .spacing(8)
            .width(Length::Fill)
            .into()
    };

    column![
        header,
        scrollable(results_list).height(Length::Fill),
    ]
    .spacing(12)
    .into()
}

/// Individual search result card with match type indicator
fn search_result_card<'a>(result: &'a SearchResultData, rank: usize) -> Element<'a, DocumentMessage> {
    // Match type badge - simplified to text only to avoid lifetime issues
    let badge_text = match result.match_type {
        MatchType::Hybrid => "K+S",
        MatchType::Keyword => "K",
        MatchType::Semantic => "S",
    };
    let badge_color = match result.match_type {
        MatchType::Hybrid => DARK_PALETTE.success,
        MatchType::Keyword => DARK_PALETTE.accent,
        MatchType::Semantic => DARK_PALETTE.info,
    };

    let match_badge = container(text(badge_text).size(9).color(DARK_PALETTE.bg_primary))
        .padding([2, 6])
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(badge_color)),
            border: iced::Border { radius: 3.0.into(), ..Default::default() },
            ..Default::default()
        });

    // Rank indicator
    let rank_text = text(format!("#{}", rank))
        .size(11)
        .color(DARK_PALETTE.text_secondary);

    // Title row with match badge
    let title_row = row![
        text(&result.document_title).size(14).color(DARK_PALETTE.text_primary),
        iced::widget::horizontal_space(),
        match_badge,
        rank_text,
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    // Chunk text (truncated to ~200 chars)
    let chunk_preview = if result.chunk_text.len() > 200 {
        format!("{}...", &result.chunk_text[..200])
    } else {
        result.chunk_text.clone()
    };

    // Score indicator
    let score_percentage = (result.score * 100.0).min(100.0);
    let score_text = text(format!("Relevance: {:.0}%", score_percentage))
        .size(10)
        .color(DARK_PALETTE.text_secondary);

    let content = column![
        title_row,
        text(chunk_preview).size(12).color(DARK_PALETTE.text_secondary),
        score_text,
    ]
    .spacing(6)
    .padding(12);

    container(content)
        .style(card_style)
        .width(Length::Fill)
        .into()
}

/// Stats section showing document counts
fn stats_section(state: &AppState) -> Element<'_, DocumentMessage> {
    let total = state.documents.documents.len();
    let filtered: Vec<_> = state.documents.filtered_documents().collect();
    let filtered_count = filtered.len();

    let stats_text = if state.documents.search_query.is_empty() {
        format!("{} documents", total)
    } else {
        format!("{} of {} documents", filtered_count, total)
    };

    row![
        text(stats_text).size(12).color(DARK_PALETTE.text_secondary),
        iced::widget::horizontal_space(),
        text(format!("OCR: {}", state.documents.ocr_status))
            .size(12)
            .color(DARK_PALETTE.text_secondary),
    ]
    .into()
}

/// Documents list section
fn documents_section(state: &AppState) -> Element<'_, DocumentMessage> {
    let filtered: Vec<_> = state.documents.filtered_documents().collect();

    if filtered.is_empty() {
        return empty_state(&state.documents.search_query);
    }

    let cards: Vec<Element<'_, DocumentMessage>> = filtered
        .into_iter()
        .map(|doc| document_card(doc))
        .collect();

    Column::with_children(cards)
        .spacing(8)
        .width(Length::Fill)
        .into()
}

/// Empty state when no documents
fn empty_state(search_query: &str) -> Element<'_, DocumentMessage> {
    let message = if search_query.is_empty() {
        column![
            text("No documents yet").size(16).color(DARK_PALETTE.text_secondary),
            text("Click \"Add\" to import documents").size(12).color(DARK_PALETTE.text_secondary),
        ]
    } else {
        column![
            text("No matching documents").size(16).color(DARK_PALETTE.text_secondary),
            text("Try a different search term").size(12).color(DARK_PALETTE.text_secondary),
        ]
    };

    container(message.spacing(8).padding(32))
        .style(card_style)
        .width(Length::Fill)
        .center_x(Length::Fill)
        .into()
}

/// Individual document card (clickable)
fn document_card(doc: &DocumentData) -> Element<'_, DocumentMessage> {
    let status_indicator = match &doc.status {
        DocumentStatus::Ready => text("Ready").size(11).color(DARK_PALETTE.success),
        DocumentStatus::Processing => text("Processing...").size(11).color(DARK_PALETTE.accent),
        DocumentStatus::Error(e) => text(format!("Error: {}", e)).size(11).color(DARK_PALETTE.error),
    };

    let title = text(&doc.title)
        .size(14)
        .color(DARK_PALETTE.text_primary);

    let metadata = row![
        text(&doc.format).size(11).color(DARK_PALETTE.accent),
        text(" • ").color(DARK_PALETTE.text_secondary),
        text(&doc.size).size(11).color(DARK_PALETTE.text_secondary),
        text(" • ").color(DARK_PALETTE.text_secondary),
        text(format!("{} chunks", doc.chunks)).size(11).color(DARK_PALETTE.text_secondary),
    ]
    .spacing(0);

    let preview_text = if doc.preview.len() > 100 {
        format!("{}...", &doc.preview[..100])
    } else {
        doc.preview.clone()
    };

    let preview = text(preview_text)
        .size(11)
        .color(DARK_PALETTE.text_secondary);

    let view_button = button(text("View").size(11))
        .style(secondary_button_style)
        .padding([4, 8])
        .on_press(DocumentMessage::ViewDocument(doc.id.clone()));

    let delete_button = button(text("Delete").size(11).color(DARK_PALETTE.error))
        .style(secondary_button_style)
        .padding([4, 8])
        .on_press(DocumentMessage::DeleteDocument(doc.id.clone()));

    let info_column = column![
        row![title, iced::widget::horizontal_space(), status_indicator].align_y(iced::Alignment::Center),
        metadata,
        preview,
    ]
    .spacing(4)
    .width(Length::Fill);

    let content = row![
        info_column,
        view_button,
        delete_button,
    ]
    .spacing(8)
    .align_y(iced::Alignment::Start)
    .padding(12);

    container(content)
        .style(card_style)
        .width(Length::Fill)
        .into()
}

/// Document detail view showing full content and chunks
fn document_detail_view<'a>(doc: &'a DocumentData, chunks: &'a [ChunkData]) -> Element<'a, DocumentMessage> {
    let back_button = button(
        row![
            text("<").size(14),
            text("Back").size(13),
        ]
        .spacing(4)
    )
    .style(secondary_button_style)
    .padding([8, 12])
    .on_press(DocumentMessage::BackToList);

    let header = row![
        back_button,
        text(&doc.title).size(20).color(DARK_PALETTE.text_primary),
        iced::widget::horizontal_space(),
    ]
    .spacing(16)
    .align_y(iced::Alignment::Center);

    // Document metadata
    let status_text = match &doc.status {
        DocumentStatus::Ready => "Ready",
        DocumentStatus::Processing => "Processing...",
        DocumentStatus::Error(e) => e.as_str(),
    };
    let status_color = match &doc.status {
        DocumentStatus::Ready => DARK_PALETTE.success,
        DocumentStatus::Processing => DARK_PALETTE.accent,
        DocumentStatus::Error(_) => DARK_PALETTE.error,
    };

    let metadata = row![
        text(&doc.format).size(12).color(DARK_PALETTE.accent),
        text(" | ").color(DARK_PALETTE.text_secondary),
        text(&doc.size).size(12).color(DARK_PALETTE.text_secondary),
        text(" | ").color(DARK_PALETTE.text_secondary),
        text(format!("{} chunks", doc.chunks)).size(12).color(DARK_PALETTE.text_secondary),
        text(" | ").color(DARK_PALETTE.text_secondary),
        text(format!("Added: {}", doc.added_at)).size(12).color(DARK_PALETTE.text_secondary),
        text(" | ").color(DARK_PALETTE.text_secondary),
        text(status_text).size(12).color(status_color),
    ]
    .spacing(0);

    // Chunks list
    let chunks_header = text(format!("Chunks ({})", chunks.len()))
        .size(16)
        .color(DARK_PALETTE.text_primary);

    let chunks_content: Element<'_, DocumentMessage> = if chunks.is_empty() {
        container(
            text("Loading chunks...")
                .size(13)
                .color(DARK_PALETTE.text_secondary)
        )
        .padding(16)
        .into()
    } else {
        let chunk_cards: Vec<Element<'_, DocumentMessage>> = chunks
            .iter()
            .map(|chunk| chunk_card(chunk))
            .collect();

        Column::with_children(chunk_cards)
            .spacing(8)
            .width(Length::Fill)
            .into()
    };

    let content = column![
        header,
        metadata,
        iced::widget::vertical_space().height(16),
        chunks_header,
        scrollable(chunks_content).height(Length::Fill),
    ]
    .spacing(12)
    .padding(24);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Individual chunk card in detail view
fn chunk_card(chunk: &ChunkData) -> Element<'_, DocumentMessage> {
    let position_badge = container(
        text(format!("#{}", chunk.position + 1))
            .size(10)
            .color(DARK_PALETTE.text_secondary)
    )
    .padding([2, 6])
    .style(|_| container::Style {
        background: Some(iced::Background::Color(DARK_PALETTE.bg_tertiary)),
        border: iced::Border { radius: 3.0.into(), ..Default::default() },
        ..Default::default()
    });

    let chunk_text = text(&chunk.text)
        .size(12)
        .color(DARK_PALETTE.text_primary);

    let content = column![
        position_badge,
        chunk_text,
    ]
    .spacing(8)
    .padding(12);

    container(content)
        .style(card_style)
        .width(Length::Fill)
        .into()
}
