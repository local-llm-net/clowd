//! The ScriptingEngine - core of the Rhai scripting system.
//!
//! Manages script execution with access to LLM, tools, and chat context.

use crate::bindings::{
    llm::{register_llm_functions, LlmSettings},
    register_context_functions, register_tool_functions,
};
use crate::error::{Result, ScriptError};
use clowd_inference::InferenceEngine;
use rhai::{Dynamic, Engine, Map};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};
use tracing::{debug, info};

/// Scripts directory relative to config dir.
const SCRIPTS_DIR: &str = "scripts";

/// Chat context available to scripts.
#[derive(Debug, Clone, Default)]
pub struct ScriptContext {
    /// Chat messages as (role, content) pairs.
    pub messages: Vec<(String, String)>,
    /// Current session title.
    pub session_title: String,
}

/// Result of script execution.
#[derive(Debug, Clone)]
pub struct ScriptResult {
    /// The main output value (converted to string).
    pub value: String,
    /// Optional thinking content if llm::think() was used.
    pub thinking: Option<String>,
}

/// The main scripting engine.
pub struct ScriptingEngine {
    /// The Rhai engine instance (wrapped in Arc<Mutex> for thread-safe access).
    rhai: Arc<Mutex<Engine>>,
    /// Inference engine for LLM calls (the registered Rhai functions hold clones).
    #[allow(dead_code)]
    inference: Arc<RwLock<InferenceEngine>>,
    /// LLM generation settings (shared with the registered Rhai functions).
    #[allow(dead_code)]
    llm_settings: Arc<RwLock<LlmSettings>>,
    /// Chat context.
    context: Arc<RwLock<ScriptContext>>,
    /// Directory for script files.
    scripts_dir: PathBuf,
}

impl ScriptingEngine {
    /// Create a new scripting engine.
    ///
    /// # Arguments
    /// * `inference` - The inference engine for LLM calls
    pub fn new(inference: Arc<RwLock<InferenceEngine>>) -> Self {
        let mut rhai = Engine::new();

        // Configure safety limits
        rhai.set_max_operations(1_000_000); // Prevent infinite loops
        rhai.set_max_string_size(10 * 1024 * 1024); // 10MB max string
        rhai.set_max_array_size(10_000); // Max array elements
        rhai.set_max_map_size(10_000); // Max map entries
        rhai.set_max_call_levels(64); // Max recursion depth

        // Create shared state
        let llm_settings = Arc::new(RwLock::new(LlmSettings::default()));
        let context = Arc::new(RwLock::new(ScriptContext::default()));

        // Register all function bindings
        register_llm_functions(&mut rhai, inference.clone(), llm_settings.clone());
        register_tool_functions(&mut rhai);
        register_context_functions(&mut rhai, context.clone());

        // Determine scripts directory
        let scripts_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("clowd")
            .join(SCRIPTS_DIR);

        info!(
            "ScriptingEngine initialized, scripts dir: {:?}",
            scripts_dir
        );

        Self {
            rhai: Arc::new(Mutex::new(rhai)),
            inference,
            llm_settings,
            context,
            scripts_dir,
        }
    }

    /// Set the scripts directory.
    pub fn with_scripts_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.scripts_dir = dir.into();
        self
    }

    /// Update the chat context.
    pub async fn update_context(&self, messages: Vec<(String, String)>, session_title: String) {
        let mut ctx = self.context.write().await;
        ctx.messages = messages;
        ctx.session_title = session_title;
        debug!(
            "Context updated: {} messages, title: {}",
            ctx.messages.len(),
            ctx.session_title
        );
    }

    /// Add a message to the context.
    pub async fn add_message(&self, role: &str, content: &str) {
        let mut ctx = self.context.write().await;
        ctx.messages.push((role.to_string(), content.to_string()));
    }

    /// Clear the context.
    pub async fn clear_context(&self) {
        let mut ctx = self.context.write().await;
        ctx.messages.clear();
        ctx.session_title.clear();
    }

    /// Run a script file by name.
    ///
    /// Looks for the script in the scripts directory with `.rhai` extension.
    pub async fn run_script(&self, name: &str) -> Result<ScriptResult> {
        // Ensure script name doesn't contain path traversal
        if name.contains("..") || name.contains('/') || name.contains('\\') {
            return Err(ScriptError::NotFound(format!(
                "Invalid script name: {}",
                name
            )));
        }

        // Build script path
        let script_path = self.scripts_dir.join(format!("{}.rhai", name));

        if !script_path.exists() {
            return Err(ScriptError::NotFound(format!(
                "Script not found: {} (looked in {:?})",
                name, self.scripts_dir
            )));
        }

        info!("Running script: {:?}", script_path);

        // Read script content
        let script_content = tokio::fs::read_to_string(&script_path).await?;

        // Execute the script
        self.run_code(&script_content).await
    }

    /// Run inline script code.
    pub async fn run_inline(&self, code: &str) -> Result<ScriptResult> {
        info!("Running inline script: {} chars", code.len());
        self.run_code(code).await
    }

    /// Internal method to run script code.
    async fn run_code(&self, code: &str) -> Result<ScriptResult> {
        let rhai = self.rhai.clone();
        let code = code.to_string();

        // Run in blocking task since Rhai execution is sync
        let result = tokio::task::spawn_blocking(move || {
            let engine = rhai.blocking_lock();
            let ast = engine.compile(&code)?;
            engine.run_ast(&ast)
        })
        .await;

        match result {
            Ok(Ok(())) => {
                // Script ran but returned unit
                Ok(ScriptResult {
                    value: String::new(),
                    thinking: None,
                })
            }
            Ok(Err(e)) => Err(e.into()),
            Err(e) => Err(ScriptError::Runtime(format!("Task panicked: {}", e))),
        }
    }

    /// Run code and get the result value.
    pub async fn eval(&self, code: &str) -> Result<ScriptResult> {
        info!("Evaluating script: {} chars", code.len());

        let rhai = self.rhai.clone();
        let code = code.to_string();

        let result = tokio::task::spawn_blocking(move || {
            let engine = rhai.blocking_lock();
            let ast = engine.compile(&code)?;
            engine.eval_ast::<Dynamic>(&ast)
        })
        .await;

        match result {
            Ok(Ok(value)) => {
                let value_str = format_dynamic(&value);
                Ok(ScriptResult {
                    value: value_str,
                    thinking: None,
                })
            }
            Ok(Err(e)) => Err(e.into()),
            Err(e) => Err(ScriptError::Runtime(format!("Task panicked: {}", e))),
        }
    }

    /// List available scripts in the scripts directory.
    pub async fn list_scripts(&self) -> Result<Vec<String>> {
        if !self.scripts_dir.exists() {
            return Ok(Vec::new());
        }

        let mut scripts = Vec::new();
        let mut entries = tokio::fs::read_dir(&self.scripts_dir).await?;

        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "rhai") {
                if let Some(name) = path.file_stem() {
                    scripts.push(name.to_string_lossy().to_string());
                }
            }
        }

        scripts.sort();
        Ok(scripts)
    }

    /// Ensure the scripts directory exists.
    pub async fn ensure_scripts_dir(&self) -> Result<()> {
        if !self.scripts_dir.exists() {
            info!("Creating scripts directory: {:?}", self.scripts_dir);
            tokio::fs::create_dir_all(&self.scripts_dir).await?;
        }
        Ok(())
    }

    /// Get the scripts directory path.
    pub fn scripts_dir(&self) -> &PathBuf {
        &self.scripts_dir
    }
}

/// Format a Rhai Dynamic value as a string.
fn format_dynamic(value: &Dynamic) -> String {
    if value.is_unit() {
        String::new()
    } else if value.is_string() {
        value.clone().into_string().unwrap_or_default()
    } else if value.is_array() {
        if let Some(arr) = value.clone().try_cast::<rhai::Array>() {
            let items: Vec<String> = arr.iter().map(format_dynamic).collect();
            format!("[{}]", items.join(", "))
        } else {
            format!("{}", value)
        }
    } else if value.is_map() {
        if let Some(map) = value.clone().try_cast::<Map>() {
            let items: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}: {}", k, format_dynamic(v)))
                .collect();
            format!("#{{{}}}", items.join(", "))
        } else {
            format!("{}", value)
        }
    } else {
        // Use Display for other types
        format!("{}", value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_dynamic_string() {
        let value = rhai::Dynamic::from("hello");
        assert_eq!(format_dynamic(&value), "hello");
    }

    #[test]
    fn test_format_dynamic_number() {
        let value = rhai::Dynamic::from(42_i64);
        let formatted = format_dynamic(&value);
        assert!(formatted.contains("42"));
    }

    #[test]
    fn test_format_dynamic_unit() {
        let value = rhai::Dynamic::UNIT;
        assert_eq!(format_dynamic(&value), "");
    }
}
