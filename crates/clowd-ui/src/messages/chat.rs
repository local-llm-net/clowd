use std::path::PathBuf;

use crate::state::{ChatMessageData, RagContextItem, SessionData};

/// Chat-related messages
#[derive(Debug, Clone)]
pub enum ChatMessage {
    // Input
    /// Input text changed
    InputChanged(String),
    /// Send the current message
    SendMessage,
    /// Stop ongoing generation
    StopGeneration,

    // Sessions
    /// Create a new chat session
    NewChat,
    /// Select an existing session
    SelectSession(String),
    /// Delete a session
    DeleteSession(String),
    /// Rename the current session
    RenameSession(String),
    /// Sessions loaded from storage
    SessionsLoaded(Vec<SessionData>),

    // Messages
    /// Messages loaded from storage
    MessagesLoaded(Vec<ChatMessageData>),
    /// A message was added
    MessageAdded {
        id: i32,
        role: String,
        content: String,
    },

    // Streaming
    /// Token received during generation
    TokenReceived {
        token: String,
        is_done: bool,
        msg_id: Option<i32>,
    },
    /// Generation error
    GenerationError(String),

    // Attachments
    /// Open file picker for attachment
    AttachFile,
    /// Remove the pending attachment
    RemoveAttachment,
    /// Attachment file was selected
    AttachmentSelected {
        path: PathBuf,
        filename: String,
        format: String,
        size: String,
    },
    /// Attachment selection was cancelled
    AttachmentCancelled,

    // Scripts
    /// Script execution result
    ScriptResult {
        result: String,
        error: Option<String>,
        msg_id: Option<i32>,
    },

    // RAG
    /// Toggle RAG mode
    ToggleRag,
    /// RAG context retrieved from documents
    RagContextRetrieved {
        context: Vec<RagContextItem>,
        original_prompt: String,
        display_msg: String,
    },
    /// Clear RAG context
    ClearRagContext,
}
