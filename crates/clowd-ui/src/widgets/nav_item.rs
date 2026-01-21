use iced::widget::{button, row, text};
use iced::Element;

use crate::messages::Message;
use crate::state::View;
use crate::theme::nav_button_style;

/// Render a navigation item widget
pub fn nav_item<'a>(label: &'a str, icon: &'a str, active: bool, view: View) -> Element<'a, Message> {
    button(
        row![
            text(icon).size(16),
            text(label).size(14),
        ]
        .spacing(10)
    )
    .width(iced::Length::Fill)
    .padding([8, 12])
    .style(nav_button_style(active))
    .on_press(Message::Navigate(view))
    .into()
}
