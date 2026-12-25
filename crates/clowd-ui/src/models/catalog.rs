//! Curated SLM Catalog for Clowd
//!
//! Uses Ollama registry models for proper stop token compatibility.
//! All models come with bundled templates, stop sequences, and system prompts.

use serde::{Deserialize, Serialize};

/// Model type classification
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModelType {
    /// Chat/instruction models
    Chat,
    /// Embedding models for RAG
    Embedding,
    /// Vision-language models
    Vision,
    /// Coding-focused models
    Coding,
}

/// Model size tier for RAM estimation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SizeTier {
    /// < 1GB RAM
    Tiny,
    /// 1-2GB RAM
    Small,
    /// 2-4GB RAM
    Medium,
    /// 4-8GB RAM
    Large,
    /// > 8GB RAM
    XLarge,
}

impl SizeTier {
    /// Estimated RAM usage in bytes
    pub fn estimated_ram(&self) -> u64 {
        match self {
            SizeTier::Tiny => 500 * 1024 * 1024,         // 500MB
            SizeTier::Small => 1500 * 1024 * 1024,       // 1.5GB
            SizeTier::Medium => 3 * 1024 * 1024 * 1024,  // 3GB
            SizeTier::Large => 6 * 1024 * 1024 * 1024,   // 6GB
            SizeTier::XLarge => 10 * 1024 * 1024 * 1024, // 10GB
        }
    }
}

/// Compatibility tier based on available RAM
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompatibilityTier {
    /// Model uses <50% of budget - runs well
    RunsWell,
    /// Model uses 50-80% of budget - may be slow
    MayBeSlow,
    /// Model exceeds budget - won't fit
    WontFit,
}

/// A model in the catalog
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogModel {
    /// Ollama model name (e.g., "llama3.2:1b", "qwen2.5:0.5b")
    pub ollama_name: String,
    /// Human-readable display name
    pub display_name: String,
    /// Short description
    pub description: String,
    /// Parameter count (e.g., "0.5B", "1B", "3B", "7B")
    pub params: String,
    /// Model type
    pub model_type: ModelType,
    /// Size tier for RAM estimation
    pub size_tier: SizeTier,
    /// Whether this is the default model for its type
    pub is_default: bool,
    /// Tags for filtering
    pub tags: Vec<String>,
    /// Special capabilities
    pub capabilities: ModelCapabilities,
}

/// Model capabilities
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelCapabilities {
    /// Supports tool/function calling
    pub tools: bool,
    /// Supports thinking/reasoning chains
    pub thinking: bool,
    /// Supports vision/image input
    pub vision: bool,
    /// Supports code generation
    pub coding: bool,
    /// Multilingual support
    pub multilingual: bool,
}

/// Get the curated catalog of Ollama models
pub fn get_catalog() -> Vec<CatalogModel> {
    vec![
        // === CHAT MODELS (smallest to largest) ===

        // Qwen3 0.6B - smallest, for very low-memory machines
        CatalogModel {
            ollama_name: "qwen3:0.6b".to_string(),
            display_name: "Qwen3 0.6B".to_string(),
            description: "Smallest option for very low-memory machines".to_string(),
            params: "0.6B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Tiny,
            is_default: false,
            tags: vec!["chat".into(), "fast".into()],
            capabilities: ModelCapabilities {
                tools: false,
                thinking: false,
                vision: false,
                coding: true,
                multilingual: true,
            },
        },
        // Qwen3.5 0.8B (Apache-2.0) - tiny current-generation model
        CatalogModel {
            ollama_name: "qwen3.5:0.8b".to_string(),
            display_name: "Qwen3.5 0.8B".to_string(),
            description: "Tiny and very fast; fine for simple questions (1.3 GB download)"
                .to_string(),
            params: "0.8B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Tiny,
            is_default: false,
            tags: vec!["chat".into(), "fast".into(), "apache-2.0".into()],
            capabilities: ModelCapabilities {
                tools: true,
                thinking: true,
                vision: false,
                coding: true,
                multilingual: true,
            },
        },
        // Qwen3.5 2B (Apache-2.0) - for 8 GB machines
        CatalogModel {
            ollama_name: "qwen3.5:2b".to_string(),
            display_name: "Qwen3.5 2B".to_string(),
            description: "Lighter on memory than 4B for 8 GB laptops (2.7 GB download)".to_string(),
            params: "2B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Small,
            is_default: false,
            tags: vec!["chat".into(), "apache-2.0".into()],
            capabilities: ModelCapabilities {
                tools: true,
                thinking: true,
                vision: false,
                coding: true,
                multilingual: true,
            },
        },
        // Recommended default: Qwen3.5 4B (Apache-2.0, Feb 2026). Strongest
        // permissively licensed model that runs comfortably on a CPU laptop:
        // 2.65 GB weights (3.3 GB pull incl. the unused vision projector),
        // ~3.5 GB RAM at 8K context (its hybrid attention
        // keeps the KV cache tiny), ~10 tok/s on 8 laptop P-cores.
        CatalogModel {
            ollama_name: "qwen3.5:4b".to_string(),
            display_name: "Qwen3.5 4B".to_string(),
            description:
                "Recommended: best quality for laptops, needs ~4 GB free RAM (3.3 GB download)"
                    .to_string(),
            params: "4B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Medium,
            is_default: true,
            tags: vec![
                "chat".into(),
                "recommended".into(),
                "default".into(),
                "apache-2.0".into(),
            ],
            capabilities: ModelCapabilities {
                tools: true,
                thinking: true,
                vision: false,
                coding: true,
                multilingual: true,
            },
        },
        // Qwen3 4B Instruct 2507 (Apache-2.0) - pure attention alternative
        CatalogModel {
            ollama_name: "qwen3:4b-instruct".to_string(),
            display_name: "Qwen3 4B Instruct 2507".to_string(),
            description: "Proven 4B instruct model (2.5 GB download)".to_string(),
            params: "4B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Medium,
            is_default: false,
            tags: vec!["chat".into(), "instruct".into(), "apache-2.0".into()],
            capabilities: ModelCapabilities {
                tools: true,
                thinking: false,
                vision: false,
                coding: true,
                multilingual: true,
            },
        },
        // Llama 3.2 1B
        CatalogModel {
            ollama_name: "llama3.2:1b".to_string(),
            display_name: "Llama 3.2 1B".to_string(),
            description: "Meta's compact instruction model".to_string(),
            params: "1B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Small,
            is_default: false,
            tags: vec!["chat".into(), "instruct".into(), "meta".into()],
            capabilities: ModelCapabilities {
                tools: false,
                thinking: false,
                vision: false,
                coding: true,
                multilingual: false,
            },
        },
        // Qwen3 1.7B
        CatalogModel {
            ollama_name: "qwen3:1.7b".to_string(),
            display_name: "Qwen3 1.7B".to_string(),
            description: "Better quality, still fast".to_string(),
            params: "1.7B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Small,
            is_default: false,
            tags: vec!["chat".into(), "quality".into()],
            capabilities: ModelCapabilities {
                tools: true,
                thinking: false,
                vision: false,
                coding: true,
                multilingual: true,
            },
        },
        // Gemma 2 2B
        CatalogModel {
            ollama_name: "gemma2:2b".to_string(),
            display_name: "Gemma 2 2B".to_string(),
            description: "Google's efficient model".to_string(),
            params: "2B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Small,
            is_default: false,
            tags: vec!["chat".into(), "google".into(), "efficient".into()],
            capabilities: ModelCapabilities {
                tools: false,
                thinking: false,
                vision: false,
                coding: true,
                multilingual: false,
            },
        },
        // Llama 3.2 3B
        CatalogModel {
            ollama_name: "llama3.2:3b".to_string(),
            display_name: "Llama 3.2 3B".to_string(),
            description: "Balanced size and capability".to_string(),
            params: "3B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Medium,
            is_default: false,
            tags: vec![
                "chat".into(),
                "instruct".into(),
                "meta".into(),
                "tools".into(),
            ],
            capabilities: ModelCapabilities {
                tools: true,
                thinking: false,
                vision: false,
                coding: true,
                multilingual: false,
            },
        },
        // Phi-3 Mini 3.8B
        CatalogModel {
            ollama_name: "phi3:mini".to_string(),
            display_name: "Phi-3 Mini".to_string(),
            description: "Microsoft's compact powerhouse".to_string(),
            params: "3.8B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Medium,
            is_default: false,
            tags: vec!["chat".into(), "microsoft".into(), "reasoning".into()],
            capabilities: ModelCapabilities {
                tools: false,
                thinking: false,
                vision: false,
                coding: true,
                multilingual: false,
            },
        },
        // Qwen3 4B
        CatalogModel {
            ollama_name: "qwen3:4b".to_string(),
            display_name: "Qwen3 4B".to_string(),
            description: "High quality with tool support".to_string(),
            params: "4B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Medium,
            is_default: false,
            tags: vec!["chat".into(), "quality".into(), "tools".into()],
            capabilities: ModelCapabilities {
                tools: true,
                thinking: false,
                vision: false,
                coding: true,
                multilingual: true,
            },
        },
        ministral("3", SizeTier::Medium),
        ministral("8", SizeTier::Large),
        ministral("14", SizeTier::XLarge),
        // Mistral 7B
        CatalogModel {
            ollama_name: "mistral:7b".to_string(),
            display_name: "Mistral 7B".to_string(),
            description: "Strong general purpose model".to_string(),
            params: "7B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Large,
            is_default: false,
            tags: vec!["chat".into(), "general".into(), "coding".into()],
            capabilities: ModelCapabilities {
                tools: true,
                thinking: false,
                vision: false,
                coding: true,
                multilingual: false,
            },
        },
        // Qwen 2.5 7B
        CatalogModel {
            ollama_name: "qwen2.5:7b".to_string(),
            display_name: "Qwen 2.5 7B".to_string(),
            description: "Multilingual with tool support".to_string(),
            params: "7B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Large,
            is_default: false,
            tags: vec![
                "chat".into(),
                "multilingual".into(),
                "tools".into(),
                "coding".into(),
            ],
            capabilities: ModelCapabilities {
                tools: true,
                thinking: false,
                vision: false,
                coding: true,
                multilingual: true,
            },
        },
        // DeepSeek R1 7B (Reasoning)
        CatalogModel {
            ollama_name: "deepseek-r1:7b".to_string(),
            display_name: "DeepSeek R1 7B".to_string(),
            description: "Advanced reasoning model".to_string(),
            params: "7B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::Large,
            is_default: false,
            tags: vec![
                "reasoning".into(),
                "thinking".into(),
                "chain-of-thought".into(),
            ],
            capabilities: ModelCapabilities {
                tools: false,
                thinking: true,
                vision: false,
                coding: true,
                multilingual: false,
            },
        },
        // Gemma 2 9B
        CatalogModel {
            ollama_name: "gemma2:9b".to_string(),
            display_name: "Gemma 2 9B".to_string(),
            description: "Google's capable model".to_string(),
            params: "9B".to_string(),
            model_type: ModelType::Chat,
            size_tier: SizeTier::XLarge,
            is_default: false,
            tags: vec!["chat".into(), "google".into(), "quality".into()],
            capabilities: ModelCapabilities {
                tools: true,
                thinking: false,
                vision: false,
                coding: true,
                multilingual: false,
            },
        },
        // === EMBEDDING MODELS ===

        // potion-base-8M (default embedder — Model2Vec static embeddings, CPU-only)
        CatalogModel {
            ollama_name: "minishlab/potion-base-8M".to_string(),
            display_name: "Potion Base 8M".to_string(),
            description: "Static 256-dim embeddings, CPU-only (Model2Vec)".to_string(),
            params: "8M".to_string(),
            model_type: ModelType::Embedding,
            size_tier: SizeTier::Tiny,
            is_default: true,
            tags: vec![
                "embedding".into(),
                "static".into(),
                "cpu".into(),
                "default".into(),
            ],
            capabilities: Default::default(),
        },
        // === VISION MODELS ===

        // moondream2 (lightweight vision)
        CatalogModel {
            ollama_name: "moondream:latest".to_string(),
            display_name: "Moondream 2".to_string(),
            description: "Lightweight vision model".to_string(),
            params: "1.8B".to_string(),
            model_type: ModelType::Vision,
            size_tier: SizeTier::Small,
            is_default: true,
            tags: vec!["vision".into(), "fast".into(), "default".into()],
            capabilities: ModelCapabilities {
                vision: true,
                ..Default::default()
            },
        },
        // LLaVA 7B
        CatalogModel {
            ollama_name: "llava:7b".to_string(),
            display_name: "LLaVA 7B".to_string(),
            description: "Full vision-language model".to_string(),
            params: "7B".to_string(),
            model_type: ModelType::Vision,
            size_tier: SizeTier::Large,
            is_default: false,
            tags: vec!["vision".into(), "quality".into()],
            capabilities: ModelCapabilities {
                vision: true,
                ..Default::default()
            },
        },
        // LLaVA-Llama3 8B
        CatalogModel {
            ollama_name: "llava-llama3:8b".to_string(),
            display_name: "LLaVA-Llama3 8B".to_string(),
            description: "LLaVA with Llama 3 backbone".to_string(),
            params: "8B".to_string(),
            model_type: ModelType::Vision,
            size_tier: SizeTier::Large,
            is_default: false,
            tags: vec!["vision".into(), "quality".into(), "llama3".into()],
            capabilities: ModelCapabilities {
                vision: true,
                ..Default::default()
            },
        },
        // === CODING MODELS ===
        // Specialized models for code completion, generation, and understanding

        // DeepSeek Coder 1.3B (default - fast)
        CatalogModel {
            ollama_name: "deepseek-coder:1.3b".to_string(),
            display_name: "DeepSeek Coder 1.3B".to_string(),
            description: "Fast code completion and generation".to_string(),
            params: "1.3B".to_string(),
            model_type: ModelType::Coding,
            size_tier: SizeTier::Small,
            is_default: false,
            tags: vec![
                "coding".into(),
                "completion".into(),
                "fast".into(),
                "default".into(),
            ],
            capabilities: ModelCapabilities {
                coding: true,
                ..Default::default()
            },
        },
        // Qwen2.5-Coder 1.5B
        CatalogModel {
            ollama_name: "qwen2.5-coder:1.5b".to_string(),
            display_name: "Qwen 2.5 Coder 1.5B".to_string(),
            description: "Alibaba's optimized coding model".to_string(),
            params: "1.5B".to_string(),
            model_type: ModelType::Coding,
            size_tier: SizeTier::Small,
            is_default: true,
            tags: vec!["coding".into(), "completion".into(), "multilingual".into()],
            capabilities: ModelCapabilities {
                coding: true,
                multilingual: true,
                ..Default::default()
            },
        },
        // StarCoder2 3B
        CatalogModel {
            ollama_name: "starcoder2:3b".to_string(),
            display_name: "StarCoder2 3B".to_string(),
            description: "BigCode's efficient coding model".to_string(),
            params: "3B".to_string(),
            model_type: ModelType::Coding,
            size_tier: SizeTier::Medium,
            is_default: false,
            tags: vec!["coding".into(), "bigcode".into(), "balanced".into()],
            capabilities: ModelCapabilities {
                coding: true,
                ..Default::default()
            },
        },
        // CodeLlama 7B
        CatalogModel {
            ollama_name: "codellama:7b".to_string(),
            display_name: "CodeLlama 7B".to_string(),
            description: "Meta's code-focused Llama model".to_string(),
            params: "7B".to_string(),
            model_type: ModelType::Coding,
            size_tier: SizeTier::Large,
            is_default: false,
            tags: vec!["coding".into(), "instruct".into(), "meta".into()],
            capabilities: ModelCapabilities {
                coding: true,
                ..Default::default()
            },
        },
        // DeepSeek Coder 6.7B
        CatalogModel {
            ollama_name: "deepseek-coder:6.7b".to_string(),
            display_name: "DeepSeek Coder 6.7B".to_string(),
            description: "High quality code generation".to_string(),
            params: "6.7B".to_string(),
            model_type: ModelType::Coding,
            size_tier: SizeTier::Large,
            is_default: false,
            tags: vec!["coding".into(), "quality".into()],
            capabilities: ModelCapabilities {
                coding: true,
                ..Default::default()
            },
        },
        // StarCoder2 7B
        CatalogModel {
            ollama_name: "starcoder2:7b".to_string(),
            display_name: "StarCoder2 7B".to_string(),
            description: "BigCode's full featured model".to_string(),
            params: "7B".to_string(),
            model_type: ModelType::Coding,
            size_tier: SizeTier::Large,
            is_default: false,
            tags: vec!["coding".into(), "bigcode".into(), "quality".into()],
            capabilities: ModelCapabilities {
                coding: true,
                ..Default::default()
            },
        },
        // Qwen2.5-Coder 7B
        CatalogModel {
            ollama_name: "qwen2.5-coder:7b".to_string(),
            display_name: "Qwen 2.5 Coder 7B".to_string(),
            description: "Best-in-class 7B coding model".to_string(),
            params: "7B".to_string(),
            model_type: ModelType::Coding,
            size_tier: SizeTier::Large,
            is_default: false,
            tags: vec!["coding".into(), "quality".into(), "tools".into()],
            capabilities: ModelCapabilities {
                coding: true,
                tools: true,
                multilingual: true,
                ..Default::default()
            },
        },
    ]
}

/// Get the default chat model
pub fn get_default_chat_model() -> CatalogModel {
    get_catalog()
        .into_iter()
        .find(|m| m.model_type == ModelType::Chat && m.is_default)
        .expect("No default chat model defined")
}

/// Get the default embedding model
pub fn get_default_embedding_model() -> CatalogModel {
    get_catalog()
        .into_iter()
        .find(|m| m.model_type == ModelType::Embedding && m.is_default)
        .expect("No default embedding model defined")
}

/// Get the default vision model
pub fn get_default_vision_model() -> CatalogModel {
    get_catalog()
        .into_iter()
        .find(|m| m.model_type == ModelType::Vision && m.is_default)
        .expect("No default vision model defined")
}

/// Get the default coding model
pub fn get_default_coding_model() -> CatalogModel {
    get_catalog()
        .into_iter()
        .find(|m| m.model_type == ModelType::Coding && m.is_default)
        .expect("No default coding model defined")
}

/// Get models by type
pub fn get_models_by_type(model_type: ModelType) -> Vec<CatalogModel> {
    get_catalog()
        .into_iter()
        .filter(|m| m.model_type == model_type)
        .collect()
}

fn ministral(size: &str, size_tier: SizeTier) -> CatalogModel {
    CatalogModel {
        ollama_name: format!("ministral-3:{size}b"),
        display_name: format!("Ministral 3 {size}B Instruct"),
        description: "Multilingual chat and code. Image input requires a matching projector."
            .into(),
        params: format!("{size}B"),
        model_type: ModelType::Chat,
        size_tier,
        is_default: false,
        tags: vec!["chat".into(), "mistral".into(), "multilingual".into()],
        capabilities: ModelCapabilities {
            coding: true,
            multilingual: true,
            vision: true,
            ..Default::default()
        },
    }
}

/// Calculate compatibility tier based on model size and available budget
pub fn get_compatibility(model: &CatalogModel, ram_budget: u64) -> CompatibilityTier {
    let model_ram = model.size_tier.estimated_ram();
    let ratio = model_ram as f64 / ram_budget as f64;

    if ratio <= 0.5 {
        CompatibilityTier::RunsWell
    } else if ratio <= 0.8 {
        CompatibilityTier::MayBeSlow
    } else {
        CompatibilityTier::WontFit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ministral_instruct_sizes() {
        let models = get_models_by_type(ModelType::Chat);
        for (size, tier) in [
            (3, SizeTier::Medium),
            (8, SizeTier::Large),
            (14, SizeTier::XLarge),
        ] {
            let id = format!("ministral-3:{size}b");
            let model = models.iter().find(|m| m.ollama_name == id).unwrap();
            assert_eq!(model.size_tier, tier);
            assert!(model.capabilities.multilingual && !model.is_default);
        }
    }

    #[test]
    fn test_catalog_has_defaults() {
        let _ = get_default_chat_model();
        let _ = get_default_embedding_model();
        let _ = get_default_vision_model();
        let _ = get_default_coding_model();
    }

    #[test]
    fn test_default_chat_is_qwen35_4b() {
        let default = get_default_chat_model();
        assert_eq!(default.ollama_name, "qwen3.5:4b");
    }

    #[test]
    fn test_default_coding_is_qwen_coder() {
        let default = get_default_coding_model();
        assert_eq!(default.ollama_name, "qwen2.5-coder:1.5b");
    }

    #[test]
    fn test_catalog_sorted_by_size() {
        let chat_models = get_models_by_type(ModelType::Chat);
        assert!(!chat_models.is_empty());

        // Verify smallest is first
        assert_eq!(chat_models[0].params, "0.6B");
    }

    #[test]
    fn test_coding_models_exist() {
        let coding_models = get_models_by_type(ModelType::Coding);
        assert!(!coding_models.is_empty());
        assert!(coding_models.len() >= 7); // We added 7 coding models
    }

    #[test]
    fn test_compatibility_tiers() {
        let model = get_default_chat_model();
        let budget_8gb = 8 * 1024 * 1024 * 1024u64;

        assert_eq!(
            get_compatibility(&model, budget_8gb),
            CompatibilityTier::RunsWell
        );
    }
}
