use iced::widget::{button, column, container, row, scrollable, text, text_input, Column};
use iced::{Element, Length};

use crate::messages::ChatMessage;
use crate::state::{AppState, ChatMessageData, SessionData};
use crate::theme::{card_style, nav_button_style, primary_button_style, secondary_button_style, text_input_style, DARK_PALETTE};

/// Scrollable ID for the chat messages area
pub fn messages_scrollable_id() -> scrollable::Id {
    scrollable::Id::new("chat-messages")
}

/// Render the chat view
pub fn chat_view(state: &AppState) -> Element<'_, ChatMessage> {
    let history_panel = history_sidebar(&state.chat.sessions, state.chat.current_session_id.as_deref());

    let main_chat = chat_main_area(state);

    row![
        history_panel,
        iced::widget::vertical_rule(1),
        main_chat,
    ]
    .into()
}

/// History sidebar with session list
fn history_sidebar<'a>(sessions: &'a [SessionData], current_id: Option<&str>) -> Element<'a, ChatMessage> {
    let header = row![
        text("History").size(14).color(DARK_PALETTE.text_primary),
        iced::widget::horizontal_space(),
        button(text("+").size(14))
            .style(secondary_button_style)
            .padding([4, 8])
            .on_press(ChatMessage::NewChat),
    ]
    .align_y(iced::Alignment::Center);

    let sessions_list: Element<'_, ChatMessage> = if sessions.is_empty() {
        container(
            text("No sessions yet")
                .size(12)
                .color(DARK_PALETTE.text_secondary)
        )
        .padding(8)
        .into()
    } else {
        let items: Vec<Element<'_, ChatMessage>> = sessions
            .iter()
            .map(|s| session_item(s, current_id))
            .collect();

        scrollable(
            Column::with_children(items)
                .spacing(2)
                .width(Length::Fill)
        )
        .height(Length::Fill)
        .into()
    };

    let content = column![
        header,
        sessions_list,
    ]
    .spacing(12)
    .padding(12);

    container(content)
        .width(200)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(iced::Background::Color(DARK_PALETTE.bg_secondary)),
            ..Default::default()
        })
        .into()
}

/// Session item in history
fn session_item<'a>(session: &'a SessionData, current_id: Option<&str>) -> Element<'a, ChatMessage> {
    let is_active = current_id == Some(&session.id);
    let session_id = session.id.clone();

    let session_info = column![
        text(&session.title)
            .size(12)
            .color(if is_active { DARK_PALETTE.text_primary } else { DARK_PALETTE.text_secondary }),
        text(&session.updated_at)
            .size(10)
            .color(DARK_PALETTE.text_secondary),
    ]
    .spacing(2);

    let delete_btn = button(text("x").size(10))
        .style(|theme, status| {
            let mut style = secondary_button_style(theme, status);
            style.background = None;
            style
        })
        .padding([2, 6])
        .on_press(ChatMessage::DeleteSession(session_id.clone()));

    let content = row![
        button(session_info)
            .style(nav_button_style(is_active))
            .padding([8, 10])
            .width(Length::Fill)
            .on_press(ChatMessage::SelectSession(session_id)),
        delete_btn,
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);

    content.into()
}

/// Main chat area
fn chat_main_area(state: &AppState) -> Element<'_, ChatMessage> {
    let messages_area = messages_view(&state.chat.messages, state.chat.is_generating);
    let input_area = input_section(state);

    let content = column![
        scrollable(messages_area)
            .id(messages_scrollable_id())
            .height(Length::Fill)
            .width(Length::Fill),
        input_area,
    ]
    .spacing(0);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(0)
        .into()
}

/// Messages view area
fn messages_view<'a>(messages: &'a [ChatMessageData], is_generating: bool) -> Element<'a, ChatMessage> {
    if messages.is_empty() {
        return empty_chat();
    }

    let message_elements: Vec<Element<'_, ChatMessage>> = messages
        .iter()
        .map(|msg| message_bubble(msg))
        .collect();

    let mut content = Column::with_children(message_elements)
        .spacing(12)
        .padding(24)
        .width(Length::Fill);

    if is_generating {
        content = content.push(
            container(
                text("Generating...")
                    .size(12)
                    .color(DARK_PALETTE.text_secondary)
            )
            .padding([8, 16])
        );
    }

    content.into()
}

/// Empty chat state
fn empty_chat<'a>() -> Element<'a, ChatMessage> {
    let content = column![
        text("Start a conversation")
            .size(18)
            .color(DARK_PALETTE.text_primary),
        text("Type a message below to begin")
            .size(13)
            .color(DARK_PALETTE.text_secondary),
    ]
    .spacing(8)
    .padding(100)
    .align_x(iced::Alignment::Center);

    container(content)
        .width(Length::Fill)
        .center_x(Length::Fill)
        .into()
}

/// Individual message bubble
fn message_bubble(msg: &ChatMessageData) -> Element<'_, ChatMessage> {
    let role_label = if msg.is_user { "You" } else { "Assistant" };
    let role_color = if msg.is_user { DARK_PALETTE.accent } else { DARK_PALETTE.success };

    let header = text(role_label)
        .size(11)
        .color(role_color);

    let content_text = text(&msg.content)
        .size(13)
        .color(DARK_PALETTE.text_primary);

    let mut bubble_content = column![header, content_text].spacing(4);

    // Add thinking section if present
    if msg.has_thinking && !msg.thinking_content.is_empty() {
        let thinking = container(
            column![
                text("Thinking")
                    .size(10)
                    .color(DARK_PALETTE.text_secondary),
                text(&msg.thinking_content)
                    .size(11)
                    .color(DARK_PALETTE.text_secondary),
            ]
            .spacing(4)
        )
        .padding(8)
        .style(|_| container::Style {
            background: Some(iced::Background::Color(DARK_PALETTE.bg_tertiary)),
            border: iced::Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });

        bubble_content = bubble_content.push(thinking);
    }

    let bg_color = if msg.is_user {
        DARK_PALETTE.bg_tertiary
    } else {
        DARK_PALETTE.bg_secondary
    };

    let bubble = container(bubble_content.padding(12))
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(bg_color)),
            border: iced::Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .width(Length::FillPortion(4));

    if msg.is_user {
        row![
            iced::widget::horizontal_space().width(Length::FillPortion(1)),
            bubble,
        ]
        .into()
    } else {
        row![
            bubble,
            iced::widget::horizontal_space().width(Length::FillPortion(1)),
        ]
        .into()
    }
}

/// Input section at the bottom
fn input_section(state: &AppState) -> Element<'_, ChatMessage> {
    let mut content = column![].spacing(0);

    // Show RAG context preview if active
    if !state.chat.rag_context.is_empty() {
        let context_header = row![
            text(format!("Using {} context sources", state.chat.rag_context.len()))
                .size(11)
                .color(DARK_PALETTE.success),
            iced::widget::horizontal_space(),
            button(text("Clear").size(10))
                .style(secondary_button_style)
                .padding([2, 8])
                .on_press(ChatMessage::ClearRagContext),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);

        // Show source titles
        let sources: String = state.chat.rag_context.iter()
            .take(3)
            .map(|c| c.document_title.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let sources_text = if state.chat.rag_context.len() > 3 {
            format!("{}...", sources)
        } else {
            sources
        };

        let context_preview = column![
            context_header,
            text(sources_text).size(10).color(DARK_PALETTE.text_secondary),
        ]
        .spacing(4)
        .padding(8);

        let context_container = container(context_preview)
            .style(|_| container::Style {
                background: Some(iced::Background::Color(DARK_PALETTE.bg_tertiary)),
                border: iced::Border {
                    color: DARK_PALETTE.success,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..Default::default()
            })
            .width(Length::Fill);

        content = content.push(
            container(context_container)
                .padding([8, 16])
                .width(Length::Fill)
        );
    }

    // Show attachment preview if present
    if let Some(attachment) = &state.chat.pending_attachment {
        let attachment_info = row![
            text(&attachment.filename).size(12).color(DARK_PALETTE.text_primary),
            text(format!(" ({}, {})", attachment.format, attachment.size))
                .size(10)
                .color(DARK_PALETTE.text_secondary),
            iced::widget::horizontal_space(),
            button(text("x").size(12))
                .style(secondary_button_style)
                .padding([4, 8])
                .on_press(ChatMessage::RemoveAttachment),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);

        let preview_text = if attachment.preview.len() > 200 {
            format!("{}...", &attachment.preview[..200])
        } else {
            attachment.preview.clone()
        };

        let attachment_preview = column![
            attachment_info,
            text(preview_text)
                .size(11)
                .color(DARK_PALETTE.text_secondary),
        ]
        .spacing(4)
        .padding(12);

        let attachment_container = container(attachment_preview)
            .style(|_| container::Style {
                background: Some(iced::Background::Color(DARK_PALETTE.bg_tertiary)),
                border: iced::Border {
                    color: DARK_PALETTE.border,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..Default::default()
            })
            .width(Length::Fill);

        content = content.push(
            container(attachment_container)
                .padding([8, 16])
                .width(Length::Fill)
        );
    }

    let input = text_input("Type a message...", &state.chat.input_text)
        .on_input(ChatMessage::InputChanged)
        .on_submit(ChatMessage::SendMessage)
        .style(text_input_style)
        .padding(12)
        .width(Length::Fill);

    let send_button = if state.chat.is_generating {
        button(text("Stop").size(13).color(DARK_PALETTE.error))
            .style(secondary_button_style)
            .padding([10, 16])
            .on_press(ChatMessage::StopGeneration)
    } else {
        button(text("Send").size(13))
            .style(primary_button_style)
            .padding([10, 16])
            .on_press(ChatMessage::SendMessage)
    };

    let attach_button = button(text("+").size(14))
        .style(secondary_button_style)
        .padding([10, 12])
        .on_press(ChatMessage::AttachFile);

    // RAG toggle button - only show if documents exist
    let rag_toggle: Element<'_, ChatMessage> = if !state.documents.documents.is_empty() {
        let (rag_label, rag_color) = if state.chat.rag_enabled {
            (format!("RAG ({})", state.documents.documents.len()), DARK_PALETTE.success)
        } else {
            ("RAG".to_string(), DARK_PALETTE.text_secondary)
        };

        let rag_style = if state.chat.rag_enabled {
            move |_theme: &iced::Theme, _status: button::Status| {
                button::Style {
                    background: Some(iced::Background::Color(DARK_PALETTE.bg_tertiary)),
                    text_color: DARK_PALETTE.success,
                    border: iced::Border {
                        color: DARK_PALETTE.success,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    ..Default::default()
                }
            }
        } else {
            move |_theme: &iced::Theme, _status: button::Status| {
                button::Style {
                    background: Some(iced::Background::Color(DARK_PALETTE.bg_tertiary)),
                    text_color: DARK_PALETTE.text_secondary,
                    border: iced::Border {
                        color: DARK_PALETTE.border,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    ..Default::default()
                }
            }
        };

        button(text(rag_label).size(11).color(rag_color))
            .style(rag_style)
            .padding([8, 10])
            .on_press(ChatMessage::ToggleRag)
            .into()
    } else {
        // Empty placeholder when no documents
        iced::widget::horizontal_space().width(0).into()
    };

    let input_row = row![
        attach_button,
        rag_toggle,
        input,
        send_button,
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    let input_container = container(input_row)
        .padding(16)
        .width(Length::Fill);

    content = content.push(input_container);

    container(content)
        .style(|_| container::Style {
            background: Some(iced::Background::Color(DARK_PALETTE.bg_secondary)),
            border: iced::Border {
                color: DARK_PALETTE.border,
                width: 1.0,
                ..Default::default()
            },
            ..Default::default()
        })
        .width(Length::Fill)
        .into()
}
