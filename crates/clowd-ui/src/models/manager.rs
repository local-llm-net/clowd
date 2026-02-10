//! Model Manager for RAM-based multi-model loading
//!
//! Manages loading multiple models based on available RAM budget.
//! Supports automatic eviction of lower-priority models when needed.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::catalog::{ModelType, SizeTier};

/// Information about a loaded model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadedModel {
    /// Model name (e.g., "qwen3:0.6b")
    pub name: String,
    /// Path to the model file
    pub path: PathBuf,
    /// Model type
    pub model_type: ModelType,
    /// Estimated RAM usage in bytes
    pub ram_usage: u64,
    /// When the model was loaded (Unix timestamp)
    pub loaded_at: u64,
}

/// Model manager for RAM-based loading
pub struct ModelManager {
    /// Currently loaded models by type
    loaded: HashMap<ModelType, LoadedModel>,
    /// Total RAM budget for models (bytes)
    ram_budget: u64,
}

impl ModelManager {
    /// Create a new model manager with calculated RAM budget
    pub fn new() -> Self {
        Self {
            loaded: HashMap::new(),
            ram_budget: Self::calculate_budget(),
        }
    }

    /// Create with a specific RAM budget (for testing)
    pub fn with_budget(budget: u64) -> Self {
        Self {
            loaded: HashMap::new(),
            ram_budget: budget,
        }
    }

    /// Calculate RAM budget based on system memory
    ///
    /// Formula: (Total RAM - 2GB reserved) * 70%
    pub fn calculate_budget() -> u64 {
        let total_ram = Self::get_total_ram();
        let reserved = 2 * 1024 * 1024 * 1024u64; // 2GB for system
        let usable = total_ram.saturating_sub(reserved);
        (usable as f64 * 0.7) as u64
    }

    /// Get total system RAM in bytes
    fn get_total_ram() -> u64 {
        #[cfg(target_os = "linux")]
        {
            if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
                for line in meminfo.lines() {
                    if line.starts_with("MemTotal:") {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        if parts.len() >= 2 {
                            if let Ok(kb) = parts[1].parse::<u64>() {
                                return kb * 1024; // Convert KB to bytes
                            }
                        }
                    }
                }
            }
        }

        #[cfg(target_os = "macos")]
        {
            use std::process::Command;
            if let Ok(output) = Command::new("sysctl")
                .args(["-n", "hw.memsize"])
                .output()
            {
                if let Ok(s) = String::from_utf8(output.stdout) {
                    if let Ok(bytes) = s.trim().parse::<u64>() {
                        return bytes;
                    }
                }
            }
        }

        #[cfg(target_os = "windows")]
        {
            // Windows: use winapi or default
            // For now, default to 8GB
        }

        // Default: assume 8GB
        8 * 1024 * 1024 * 1024
    }

    /// Get the RAM budget
    pub fn budget(&self) -> u64 {
        self.ram_budget
    }

    /// Get currently used RAM
    pub fn used_ram(&self) -> u64 {
        self.loaded.values().map(|m| m.ram_usage).sum()
    }

    /// Get available RAM
    pub fn available_ram(&self) -> u64 {
        self.ram_budget.saturating_sub(self.used_ram())
    }

    /// Check if a model of given size can be loaded
    pub fn can_load(&self, size: u64) -> bool {
        self.used_ram() + size <= self.ram_budget
    }

    /// Check if a model of given size can be loaded after potential eviction
    pub fn can_load_with_eviction(&self, size: u64, model_type: ModelType) -> bool {
        // Can always load if it fits directly
        if self.can_load(size) {
            return true;
        }

        // Check if evicting lower-priority models would free enough space
        let mut potential_freed = 0u64;
        for (mtype, model) in &self.loaded {
            if Self::priority(*mtype) < Self::priority(model_type) {
                potential_freed += model.ram_usage;
            }
        }

        self.used_ram() - potential_freed + size <= self.ram_budget
    }

    /// Get priority for a model type (higher = more important, don't evict)
    fn priority(model_type: ModelType) -> u8 {
        match model_type {
            ModelType::Chat => 4,      // Highest priority
            ModelType::Coding => 3,    // High priority (coding models for API)
            ModelType::Embedding => 2, // Medium priority
            ModelType::Vision => 1,    // Lowest priority
        }
    }

    /// Get the loaded model of a specific type
    pub fn get_loaded(&self, model_type: ModelType) -> Option<&LoadedModel> {
        self.loaded.get(&model_type)
    }

    /// Get all loaded models
    pub fn get_all_loaded(&self) -> Vec<&LoadedModel> {
        self.loaded.values().collect()
    }

    /// Check if a model type is loaded
    pub fn is_loaded(&self, model_type: ModelType) -> bool {
        self.loaded.contains_key(&model_type)
    }

    /// Register a loaded model (called after actual model loading succeeds)
    pub fn register_loaded(
        &mut self,
        name: String,
        path: PathBuf,
        model_type: ModelType,
        size_tier: SizeTier,
    ) {
        let loaded_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        self.loaded.insert(
            model_type,
            LoadedModel {
                name,
                path,
                model_type,
                ram_usage: size_tier.estimated_ram(),
                loaded_at,
            },
        );
    }

    /// Unregister a model (called after actual model unloading)
    pub fn unregister(&mut self, model_type: ModelType) -> Option<LoadedModel> {
        self.loaded.remove(&model_type)
    }

    /// Get models to evict to make room for a new model
    ///
    /// Returns models in order they should be evicted (lowest priority first)
    pub fn get_eviction_candidates(&self, needed_size: u64, requesting_type: ModelType) -> Vec<ModelType> {
        if self.can_load(needed_size) {
            return vec![];
        }

        let mut candidates = Vec::new();
        let mut freed = 0u64;
        let required = needed_size.saturating_sub(self.available_ram());

        // Collect candidates by priority (lowest first)
        let mut by_priority: Vec<_> = self
            .loaded
            .iter()
            .filter(|(mtype, _)| Self::priority(**mtype) < Self::priority(requesting_type))
            .collect();

        by_priority.sort_by_key(|(mtype, _)| Self::priority(**mtype));

        for (mtype, model) in by_priority {
            if freed >= required {
                break;
            }
            candidates.push(*mtype);
            freed += model.ram_usage;
        }

        candidates
    }

    /// Get usage statistics
    pub fn get_stats(&self) -> ManagerStats {
        ManagerStats {
            ram_budget: self.ram_budget,
            ram_used: self.used_ram(),
            ram_available: self.available_ram(),
            loaded_count: self.loaded.len(),
            chat_loaded: self.is_loaded(ModelType::Chat),
            embedding_loaded: self.is_loaded(ModelType::Embedding),
            vision_loaded: self.is_loaded(ModelType::Vision),
            coding_loaded: self.is_loaded(ModelType::Coding),
        }
    }
}

impl Default for ModelManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Manager statistics for UI display
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagerStats {
    /// Total RAM budget in bytes
    pub ram_budget: u64,
    /// Currently used RAM in bytes
    pub ram_used: u64,
    /// Available RAM in bytes
    pub ram_available: u64,
    /// Number of loaded models
    pub loaded_count: usize,
    /// Whether a chat model is loaded
    pub chat_loaded: bool,
    /// Whether an embedding model is loaded
    pub embedding_loaded: bool,
    /// Whether a vision model is loaded
    pub vision_loaded: bool,
    /// Whether a coding model is loaded
    pub coding_loaded: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_budget_calculation() {
        let manager = ModelManager::new();
        assert!(manager.budget() > 0);
    }

    #[test]
    fn test_can_load() {
        let manager = ModelManager::with_budget(4 * 1024 * 1024 * 1024); // 4GB
        assert!(manager.can_load(1 * 1024 * 1024 * 1024)); // 1GB
        assert!(!manager.can_load(5 * 1024 * 1024 * 1024)); // 5GB
    }

    #[test]
    fn test_register_unregister() {
        let mut manager = ModelManager::with_budget(8 * 1024 * 1024 * 1024);

        manager.register_loaded(
            "qwen3:0.6b".to_string(),
            PathBuf::from("/models/qwen3-0.6b.gguf"),
            ModelType::Chat,
            SizeTier::Tiny,
        );

        assert!(manager.is_loaded(ModelType::Chat));
        assert!(!manager.is_loaded(ModelType::Embedding));

        let unloaded = manager.unregister(ModelType::Chat);
        assert!(unloaded.is_some());
        assert!(!manager.is_loaded(ModelType::Chat));
    }

    #[test]
    fn test_eviction_priority() {
        let mut manager = ModelManager::with_budget(2 * 1024 * 1024 * 1024); // 2GB

        // Load vision model first
        manager.register_loaded(
            "moondream:latest".to_string(),
            PathBuf::from("/models/moondream.gguf"),
            ModelType::Vision,
            SizeTier::Small, // 1.5GB
        );

        // Try to load chat model that needs eviction
        let candidates = manager.get_eviction_candidates(
            SizeTier::Small.estimated_ram(),
            ModelType::Chat,
        );

        // Should evict vision (lower priority than chat)
        assert!(candidates.contains(&ModelType::Vision));
    }
}
