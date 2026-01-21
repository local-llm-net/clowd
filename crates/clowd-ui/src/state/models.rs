use std::collections::HashMap;

/// Model information for display
#[derive(Debug, Clone)]
pub struct ModelInfoData {
    pub id: String,
    pub name: String,
    pub size: String,
    pub status: ModelStatus,
    pub compatibility: String,
}

/// Model status
#[derive(Debug, Clone, PartialEq)]
pub enum ModelStatus {
    /// Model is available for download
    Available,
    /// Model is being downloaded
    Downloading { progress: f32 },
    /// Model is downloaded and ready to load
    Ready,
    /// Model is being loaded
    Loading,
    /// Model is loaded and ready to use
    Loaded,
}

impl Default for ModelStatus {
    fn default() -> Self {
        Self::Available
    }
}

impl ModelStatus {
    /// Get display text for the status
    pub fn display_text(&self) -> String {
        match self {
            Self::Available => "Download".to_string(),
            Self::Downloading { progress } => format!("{:.0}%", progress * 100.0),
            Self::Ready => "Load".to_string(),
            Self::Loading => "Loading...".to_string(),
            Self::Loaded => "Loaded".to_string(),
        }
    }

    /// Check if action button should be enabled
    pub fn is_actionable(&self) -> bool {
        matches!(self, Self::Available | Self::Ready)
    }
}

/// Download progress information
#[derive(Debug, Clone)]
pub struct DownloadProgress {
    pub percentage: f32,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub status_text: String,
}

/// Models-related state
#[derive(Debug, Clone, Default)]
pub struct ModelsState {
    /// All available models
    pub models: Vec<ModelInfoData>,

    /// Active downloads
    pub downloading: HashMap<String, DownloadProgress>,

    /// Currently loading model ID
    pub loading_model_id: Option<String>,

    /// Currently loaded model ID
    pub loaded_model_id: Option<String>,
}

impl ModelsState {
    /// Get a model by ID
    pub fn get_model(&self, id: &str) -> Option<&ModelInfoData> {
        self.models.iter().find(|m| m.id == id)
    }

    /// Get a mutable model by ID
    pub fn get_model_mut(&mut self, id: &str) -> Option<&mut ModelInfoData> {
        self.models.iter_mut().find(|m| m.id == id)
    }

    /// Update model status
    pub fn update_status(&mut self, id: &str, status: ModelStatus) {
        if let Some(model) = self.get_model_mut(id) {
            model.status = status;
        }
    }

    /// Set download progress
    pub fn set_download_progress(&mut self, id: &str, progress: DownloadProgress) {
        self.downloading.insert(id.to_string(), progress);
    }

    /// Remove download progress
    pub fn clear_download(&mut self, id: &str) {
        self.downloading.remove(id);
    }
}
