use std::collections::HashMap;

use iced::Subscription;

use crate::messages::ModelMessage;
use crate::state::DownloadProgress;

/// Subscription for model download progress
/// This will be implemented in Phase 6
pub fn download_subscription(_downloads: &HashMap<String, DownloadProgress>) -> Subscription<ModelMessage> {
    // Placeholder - returns no subscription
    Subscription::none()
}
