use iced::widget::{button, container, scrollable, text_input};
use iced::{Background, Border, Color, Theme};

use super::colors::DARK_PALETTE;

/// Create the custom dark theme
pub fn dark_theme() -> Theme {
    Theme::custom(
        String::from("Clowd Dark"),
        iced::theme::Palette {
            background: DARK_PALETTE.bg_primary,
            text: DARK_PALETTE.text_primary,
            primary: DARK_PALETTE.accent,
            success: DARK_PALETTE.success,
            danger: DARK_PALETTE.error,
        },
    )
}

/// Sidebar container style
pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(DARK_PALETTE.bg_secondary)),
        ..Default::default()
    }
}

/// Card container style
pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(DARK_PALETTE.bg_tertiary)),
        border: Border {
            color: DARK_PALETTE.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

/// Primary button style
pub fn primary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let base = button::Style {
        background: Some(Background::Color(DARK_PALETTE.accent)),
        text_color: Color::WHITE,
        border: Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    };

    match status {
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(Color::from_rgb(0.145, 0.388, 0.922))), // Darker blue
            ..base
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(Color::from_rgb(0.118, 0.318, 0.757))), // Even darker
            ..base
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(DARK_PALETTE.bg_tertiary)),
            text_color: DARK_PALETTE.text_secondary,
            ..base
        },
        _ => base,
    }
}

/// Navigation button style
pub fn nav_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let bg_color = if active {
            DARK_PALETTE.bg_tertiary
        } else {
            match status {
                button::Status::Hovered => DARK_PALETTE.bg_tertiary,
                _ => Color::TRANSPARENT,
            }
        };

        button::Style {
            background: Some(Background::Color(bg_color)),
            text_color: if active {
                DARK_PALETTE.text_primary
            } else {
                DARK_PALETTE.text_secondary
            },
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

/// Secondary button style (for less prominent actions)
pub fn secondary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let base = button::Style {
        background: Some(Background::Color(DARK_PALETTE.bg_tertiary)),
        text_color: DARK_PALETTE.text_primary,
        border: Border {
            color: DARK_PALETTE.border,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    };

    match status {
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(Color::from_rgb(0.180, 0.180, 0.180))),
            ..base
        },
        _ => base,
    }
}

/// Text input style
pub fn text_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(DARK_PALETTE.bg_tertiary),
        border: Border {
            color: match status {
                text_input::Status::Focused => DARK_PALETTE.accent,
                _ => DARK_PALETTE.border,
            },
            width: 1.0,
            radius: 8.0.into(),
        },
        icon: DARK_PALETTE.text_secondary,
        placeholder: DARK_PALETTE.text_secondary,
        value: DARK_PALETTE.text_primary,
        selection: DARK_PALETTE.accent,
    }
}

/// Scrollable style
pub fn scrollable_style(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let rail = scrollable::Rail {
        background: Some(Background::Color(Color::TRANSPARENT)),
        border: Border::default(),
        scroller: scrollable::Scroller {
            color: match status {
                scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => {
                    DARK_PALETTE.text_secondary
                }
                _ => Color::from_rgba(0.5, 0.5, 0.5, 0.3),
            },
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
        },
    };

    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
    }
}
