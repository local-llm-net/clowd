use crate::state::SettingsTab;

/// Settings-related messages
#[derive(Debug, Clone)]
pub enum SettingsMessage {
    // Navigation
    /// Select a settings tab
    SelectTab(SettingsTab),

    // Actions
    /// Save settings
    SaveSettings,
    /// Reset settings to defaults
    ResetSettings,
    /// Settings were saved (result)
    SettingsSaved(Result<(), String>),

    // Inference changes
    PreferGpuChanged(bool),
    ThreadsChanged(i32),
    UseMmapChanged(bool),
    ContextSizeChanged(i32),
    MaxTokensChanged(i32),
    BatchSizeChanged(i32),
    TemperatureChanged(f32),
    TopPChanged(f32),
    TopKChanged(i32),

    // Embedding Model changes
    EmbeddingModelIdChanged(String),
    EmbeddingModelCustomPathChanged(String),
    AutoDownloadEmbeddingChanged(bool),

    // Chunking changes
    ChunkSizeChanged(i32),
    ChunkOverlapChanged(i32),
    MinChunkSizeChanged(i32),

    // Retrieval changes
    KeywordWeightChanged(f32),
    SemanticWeightChanged(f32),
    RetrievalTopKChanged(i32),
    RrfKChanged(f32),

    // API changes
    ApiEnabledChanged(bool),
    ApiPortChanged(i32),
    ApiHostChanged(String),

    // Appearance changes
    ThemeChanged(String),
    FontSizeChanged(i32),
}
