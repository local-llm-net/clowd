use std::path::PathBuf;

/// Chat message data
#[derive(Debug, Clone)]
pub struct ChatMessageData {
    pub id: i32,
    pub role: String,
    pub content: String,
    pub is_user: bool,
    pub has_thinking: bool,
    pub thinking_content: String,
    pub has_attachment: bool,
    pub attachment: Option<ChatAttachment>,
}

/// File attachment in chat
#[derive(Debug, Clone)]
pub struct ChatAttachment {
    pub filename: String,
    pub format: String,
    pub preview: String,
    pub size: String,
    pub processing: bool,
}

/// Chat session data
#[derive(Debug, Clone)]
pub struct SessionData {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    pub is_active: bool,
}

/// Pending generation request
#[derive(Debug, Clone)]
pub struct PendingGeneration {
    /// The prompt to generate from
    pub prompt: String,
    /// The message ID to update with the response
    pub message_id: i32,
    /// Max tokens to generate
    pub max_tokens: usize,
    /// Unique ID for this generation request
    pub request_id: u64,
}

/// Chat-related state
#[derive(Debug, Clone, Default)]
pub struct ChatState {
    /// All messages in the current session
    pub messages: Vec<ChatMessageData>,

    /// All available sessions
    pub sessions: Vec<SessionData>,

    /// Current session ID
    pub current_session_id: Option<String>,

    /// Current session title
    pub current_session_title: String,

    /// Input text field content
    pub input_text: String,

    /// Whether inference is currently running
    pub is_generating: bool,

    /// Tokens per second during generation
    pub tokens_per_second: f32,

    /// Whether there's a pending attachment
    pub has_pending_attachment: bool,

    /// The pending attachment data
    pub pending_attachment: Option<ChatAttachment>,

    /// Path to the pending attachment file
    pub pending_attachment_path: Option<PathBuf>,

    /// ID of the message being streamed
    pub streaming_message_id: Option<i32>,

    /// Pending generation request (for subscription to pick up)
    pub pending_generation: Option<PendingGeneration>,

    /// Counter for generating unique request IDs
    pub request_counter: u64,

    /// Whether RAG (Retrieval-Augmented Generation) is enabled
    pub rag_enabled: bool,

    /// Whether RAG context is currently being retrieved
    pub rag_active: bool,

    /// RAG context items retrieved for the current query
    pub rag_context: Vec<RagContextItem>,
}

/// Context item retrieved from documents for RAG
#[derive(Debug, Clone)]
pub struct RagContextItem {
    pub document_title: String,
    pub chunk_text: String,
    pub score: f32,
}

impl ChatState {
    /// Add a new message to the chat
    pub fn add_message(&mut self, id: i32, role: &str, content: &str, is_user: bool) {
        self.messages.push(ChatMessageData {
            id,
            role: role.to_string(),
            content: content.to_string(),
            is_user,
            has_thinking: false,
            thinking_content: String::new(),
            has_attachment: false,
            attachment: None,
        });
    }

    /// Update the content of a message by ID
    pub fn update_message_content(&mut self, id: i32, content: &str) {
        if let Some(msg) = self.messages.iter_mut().find(|m| m.id == id) {
            msg.content = content.to_string();
        }
    }

    /// Append content to a message
    pub fn append_to_message(&mut self, id: i32, token: &str) {
        if let Some(msg) = self.messages.iter_mut().find(|m| m.id == id) {
            msg.content.push_str(token);
        }
    }

    /// Clear all messages
    pub fn clear_messages(&mut self) {
        self.messages.clear();
    }

    /// Get the next message ID
    pub fn next_message_id(&self) -> i32 {
        self.messages.iter().map(|m| m.id).max().unwrap_or(0) + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_message() {
        let mut state = ChatState::default();
        state.add_message(1, "user", "Hello", true);

        assert_eq!(state.messages.len(), 1);
        assert_eq!(state.messages[0].id, 1);
        assert_eq!(state.messages[0].content, "Hello");
        assert_eq!(state.messages[0].role, "user");
        assert!(state.messages[0].is_user);
    }

    #[test]
    fn test_add_multiple_messages() {
        let mut state = ChatState::default();
        state.add_message(1, "user", "Hello", true);
        state.add_message(2, "assistant", "Hi there!", false);

        assert_eq!(state.messages.len(), 2);
        assert!(state.messages[0].is_user);
        assert!(!state.messages[1].is_user);
    }

    #[test]
    fn test_append_to_message() {
        let mut state = ChatState::default();
        state.add_message(1, "assistant", "Hello", false);
        state.append_to_message(1, " world");

        assert_eq!(state.messages[0].content, "Hello world");
    }

    #[test]
    fn test_append_to_nonexistent_message() {
        let mut state = ChatState::default();
        state.add_message(1, "assistant", "Hello", false);
        state.append_to_message(99, " world"); // Should not panic

        assert_eq!(state.messages[0].content, "Hello");
    }

    #[test]
    fn test_update_message_content() {
        let mut state = ChatState::default();
        state.add_message(1, "user", "Hello", true);
        state.update_message_content(1, "Updated content");

        assert_eq!(state.messages[0].content, "Updated content");
    }

    #[test]
    fn test_clear_messages() {
        let mut state = ChatState::default();
        state.add_message(1, "user", "Hello", true);
        state.add_message(2, "assistant", "Hi", false);
        state.clear_messages();

        assert!(state.messages.is_empty());
    }

    #[test]
    fn test_next_message_id_empty() {
        let state = ChatState::default();
        assert_eq!(state.next_message_id(), 1);
    }

    #[test]
    fn test_next_message_id_with_messages() {
        let mut state = ChatState::default();
        state.add_message(1, "user", "Hello", true);
        assert_eq!(state.next_message_id(), 2);

        state.add_message(5, "assistant", "Hi", false);
        assert_eq!(state.next_message_id(), 6);
    }

    #[test]
    fn test_default_state() {
        let state = ChatState::default();

        assert!(state.messages.is_empty());
        assert!(state.sessions.is_empty());
        assert!(state.current_session_id.is_none());
        assert!(state.current_session_title.is_empty());
        assert!(state.input_text.is_empty());
        assert!(!state.is_generating);
        assert!(!state.has_pending_attachment);
        assert!(state.pending_attachment.is_none());
        assert!(state.pending_generation.is_none());
        assert!(!state.rag_enabled);
        assert!(!state.rag_active);
        assert!(state.rag_context.is_empty());
    }
}
