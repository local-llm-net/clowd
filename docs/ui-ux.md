# UI/UX Design

## Design Philosophy

clowd aims to combine the polish of cloud AI products (Claude, ChatGPT) with the speed and privacy of local-first software. The UI should feel familiar to users of modern AI assistants while emphasizing what makes local different: instant responses, offline capability, and full data ownership.

### Core Principles
- **Instant feedback**: Local inference means no network latency. The UI should feel snappier than cloud alternatives.
- **Progressive disclosure**: Simple by default, powerful when needed. Regular users see a clean chat; developers discover CLI integration and keyboard shortcuts.
- **Offline-native**: Never show spinners waiting for network. Status indicators reflect local model state, not connection state.
- **Transparent performance**: Show model memory usage, token throughput, and inference time. Users should understand what their hardware is doing.
- **Keyboard-first for developers**: Every action accessible via keyboard. Command palette for power users.

---

## Target Personas

### Regular User (Primary)
- Wants a private AI assistant that "just works"
- Values simplicity over configurability
- Expects chat interface similar to ChatGPT/Claude
- Key workflows: chat, ask questions about documents, simple automations

**Design priorities**: Clean defaults, guided onboarding, minimal settings, clear status indicators.

### Developer (Secondary)
- Wants local AI integrated into their workflow
- Values keyboard shortcuts, CLI access, and APIs
- Expects power-user features and customization
- Key workflows: code assistance, document search, API integration, prompt engineering

**Design priorities**: Command palette, keyboard navigation, CLI parity, extensibility.

---

## Core Screens

### 1. Chat View (Primary)

The main interface. Inspired by Claude's clean layout and ChatGPT's responsiveness.

```
+------------------+----------------------------------------+
|                  |                                        |
|  Conversations   |            Chat Area                   |
|  --------------- |  +----------------------------------+  |
|  > Project A     |  | Model: llama-3.2-3b | 2.1 GB     |  |
|    - Chat 1      |  +----------------------------------+  |
|    - Chat 2      |                                        |
|  > Project B     |  [User message bubble]                 |
|    - Chat 3      |                                        |
|                  |  [Assistant response with streaming]   |
|  [+ New Chat]    |                                        |
|                  |  [Retrieved context indicator]         |
|  --------------- |  [Web search results indicator]        |
|  Collections     |                                        |
|  > Work Docs     |  +----------------------------------+  |
|  > Research      |  |  Type a message...          [>]  |  |
|                  |  +----------------------------------+  |
|  --------------- |  [+] [Image] [Mic] [Docs] [Web] [Cmd+K]|
|  Tools           |                                        |
|  [ ] Web Search  |                                        |
|  [ ] Calculator  |                                        |
+------------------+----------------------------------------+
```

**Key elements**:
- **Sidebar**: Conversations organized by Projects, Collections, and Tools toggles
- **Model indicator**: Always visible, shows current model and memory usage
- **Streaming responses**: Character-by-character with subtle typing indicator
- **Retrieved context**: When RAG is used, show expandable "Sources" section
- **Web results**: When web search is used, show expandable "Web Sources" section
- **Input area**: Multi-line with multimodal inputs and tool triggers
- **Input actions**: Attach files, add images, voice input, search docs, web search, command palette

### 2. Workspace/Artifact Panel (Side Panel)

Inspired by Claude Artifacts and ChatGPT Canvas. A dedicated space for generated content.

```
+----------------------------------------+------------------+
|            Chat Area                   |    Workspace     |
|                                        |  -------------- |
|  [Conversation...]                     |  [Code]  [Doc]   |
|                                        |                  |
|  "Here's the Python script..."         |  ```python       |
|                                        |  def process():  |
|                                        |      ...         |
|                                        |  ```             |
|                                        |                  |
|                                        |  [Copy] [Save]   |
|                                        |  [Run] [Edit]    |
+----------------------------------------+------------------+
```

**Features**:
- Opens automatically when the model generates code, documents, or structured content
- Tabs for multiple artifacts in one session
- Syntax highlighting for code
- Copy, save to file, or execute (for safe operations)
- Persists across sessions within a Project

### 3. Document Ingestion

Simple drag-and-drop interface for adding documents to the knowledge base.

```
+----------------------------------------------------------+
|                    Add Documents                          |
|  +----------------------------------------------------+  |
|  |                                                    |  |
|  |     Drag files or folders here                     |  |
|  |     or [Browse Files]                              |  |
|  |                                                    |  |
|  |     Supported: PDF, TXT, MD, DOCX, HTML, Code      |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Recent Imports:                                         |
|  [x] project-notes.md        Indexed   128 chunks       |
|  [~] research-paper.pdf      Processing... 45%          |
|  [!] large-file.docx         Queued                     |
|                                                          |
|  Collection: [Work Docs v]   [Import]                   |
+----------------------------------------------------------+
```

**Features**:
- Progress indicators for chunking, embedding, and indexing
- Collection/workspace assignment
- Chunk count and status per document
- Background processing with job queue visibility

### 4. Search & Retrieval

Dedicated search interface for exploring ingested documents.

```
+----------------------------------------------------------+
|  Search Documents                              [Cmd+F]   |
|  +----------------------------------------------------+  |
|  |  How does authentication work?                     |  |
|  +----------------------------------------------------+  |
|  [Semantic] [Keyword] [Hybrid]     Collection: [All v]  |
|                                                          |
|  Results (12 found, 0.3s):                              |
|  +----------------------------------------------------+  |
|  | auth-design.md                          Score: 0.89 | |
|  | "The authentication flow uses JWT tokens stored..." | |
|  | [Open] [Ask about this] [Copy]                      | |
|  +----------------------------------------------------+  |
|  | api-docs.md                             Score: 0.76 | |
|  | "Users authenticate via /api/login endpoint..."     | |
|  +----------------------------------------------------+  |
+----------------------------------------------------------+
```

**Features**:
- Toggle between semantic, keyword, and hybrid search
- Filter by collection/workspace
- Relevance scores visible
- Quick actions: open source, start chat with context, copy

### 5. Settings

Minimal but complete. Progressive disclosure for advanced options.

```
+----------------------------------------------------------+
|  Settings                                                |
|  --------------------------------------------------------|
|  General          | Model Management                     |
|  Appearance       | +--------------------------------+   |
|  Models           | | llama-3.2-3b     [Active]      |   |
|  Keyboard         | | 2.1 GB | CPU | 15 tok/s        |   |
|  Advanced         | | [Benchmark] [Remove]           |   |
|                   | +--------------------------------+   |
|                   | | phi-3-mini       [Downloaded]  |   |
|                   | | 1.8 GB | CPU | 22 tok/s        |   |
|                   | | [Activate] [Remove]            |   |
|                   | +--------------------------------+   |
|                   |                                      |
|                   | [+ Download Model]                   |
|                   |                                      |
|                   | Performance:                         |
|                   | [ ] Show token throughput            |
|                   | [ ] Show memory usage                |
+----------------------------------------------------------+
```

**Sections**:
- **General**: Language, startup behavior, data location
- **Appearance**: Theme (light/dark/system), font size, density
- **Models**: Download, activate, benchmark, remove
- **Tools**: Enable/disable tools, API keys for web search
- **API**: Local OpenAI-compatible API settings
- **MCP**: Model Context Protocol server configuration
- **Keyboard**: Customize shortcuts, view all bindings
- **Advanced**: Context window, chunk size, embedding model, export/import data

### 6. API Settings

Configure the local OpenAI-compatible API for external integrations.

```
+----------------------------------------------------------+
|  API Settings                                            |
|  --------------------------------------------------------|
|  Local API Server                                        |
|  +----------------------------------------------------+  |
|  | [ x ] Enable local API server                      |  |
|  |                                                    |  |
|  | Endpoint: http://localhost:7878                    |  |
|  | Port: [7878]                                       |  |
|  |                                                    |  |
|  | [   ] Require API key for localhost                |  |
|  | [   ] Allow network access (not just localhost)    |  |
|  |       Warning: Exposes API to your local network   |  |
|  +----------------------------------------------------+  |
|                                                          |
|  API Key (for network access):                           |
|  [sk-clowd-xxxxxxxxxxxxx]              [Regenerate]     |
|                                                          |
|  Supported Endpoints:                                    |
|  +----------------------------------------------------+  |
|  | POST /v1/chat/completions    Chat with models      |  |
|  | POST /v1/embeddings          Generate embeddings   |  |
|  | GET  /v1/models              List available models |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Usage Example:                                          |
|  curl http://localhost:7878/v1/chat/completions \        |
|    -H "Content-Type: application/json" \                 |
|    -d '{"model":"llama-3.2-3b","messages":[...]}'       |
+----------------------------------------------------------+
```

### 7. MCP Settings

Configure Model Context Protocol servers for extended tool capabilities.

```
+----------------------------------------------------------+
|  MCP Servers                                             |
|  --------------------------------------------------------|
|  Model Context Protocol enables models to use external   |
|  tools and data sources.                                 |
|                                                          |
|  Built-in Servers:                                       |
|  +----------------------------------------------------+  |
|  | [x] File System     Read/write local files         |  |
|  | [x] Web Search      Search the internet            |  |
|  | [x] Calculator      Mathematical operations        |  |
|  | [x] Shell           Execute shell commands         |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Custom Servers:                                         |
|  +----------------------------------------------------+  |
|  | github-mcp          github.com/...     [Connected] |  |
|  | postgres-mcp        localhost:5432     [Connected] |  |
|  | [+ Add MCP Server]                                 |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Add Custom Server:                                      |
|  +----------------------------------------------------+  |
|  | Name: [                    ]                       |  |
|  | Command: [npx -y @modelcontextprotocol/server-xxx] |  |
|  | Environment Variables:                              |  |
|  | [+ Add Variable]                                   |  |
|  |                                    [Test] [Save]   |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Note: MCP tools are only available when using models   |
|  that support function calling (tool use).               |
+----------------------------------------------------------+
```

### 8. Model Hub

Dedicated interface for discovering, downloading, and managing models. Powered by Mullama's Hugging Face integration for model discovery and downloads.

**System Resources Banner** (always visible):
```
+----------------------------------------------------------+
|  Your System: 16 GB RAM | 8 cores | RTX 4070 12GB | 45 GB|
|  GPU detected! Models up to 13B run great on your system |
+----------------------------------------------------------+
```

For CPU-only systems:
```
+----------------------------------------------------------+
|  Your System: 16 GB RAM | 8 cores | No GPU | 45 GB free  |
|  Recommended: Models up to 7B (Q4) for good performance  |
+----------------------------------------------------------+
```

```
+----------------------------------------------------------+
|  Model Hub                                     [Cmd+M]   |
|  --------------------------------------------------------|
|  [Chat Models]  [Embedding]  [Audio (Whisper)]           |
|                                                          |
|  Installed Models:                                       |
|  +----------------------------------------------------+  |
|  | llama-3.2-3b                          [Active]     |  |
|  | Disk: 2.1 GB | RAM: 4 GB | Your speed: 18 tok/s    |  |
|  | Status: [====] Runs well on your system            |  |
|  | [Benchmark] [Update] [Remove]                      |  |
|  +----------------------------------------------------+  |
|  | phi-3-mini                            [Idle]       |  |
|  | Disk: 1.8 GB | RAM: 3 GB | Your speed: 24 tok/s    |  |
|  | Status: [====] Runs well on your system            |  |
|  | [Activate] [Benchmark] [Remove]                    |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Storage: 4.2 GB used | 45 GB available                 |
+----------------------------------------------------------+
```

**Available Models Tab** (from Hugging Face via Mullama):
```
+----------------------------------------------------------+
|  Available Models                    [Filter v] [Search] |
|  Your system: 16 GB RAM | Showing compatible models      |
|  --------------------------------------------------------|
|  [All] [Runs Well] [May Be Slow] [Won't Fit]             |
|                                                          |
|  +----------------------------------------------------+  |
|  | llama-3.2-3b                 [RECOMMENDED]         |  |
|  | Disk: 2.1 GB | RAM: 4 GB | Est. speed: 15-20 tok/s |  |
|  | [====] Runs well on your system                    |  |
|  | Best for: General chat, quick responses            |  |
|  | [Download]                                         |  |
|  +----------------------------------------------------+  |
|  | llama-3.3-7b-Q4_K_M                                |  |
|  | Disk: 4.7 GB | RAM: 8 GB | Est. speed: 8-12 tok/s  |  |
|  | [=== ] Will run, may be slower                     |  |
|  | Best for: Complex reasoning, longer context        |  |
|  | [Download]                                         |  |
|  +----------------------------------------------------+  |
|  | llama-3.3-70b-Q4_K_M                   [DISABLED]  |  |
|  | Disk: 40 GB | RAM: 48 GB                           |  |
|  | [    ] Won't fit - requires 48 GB RAM              |  |
|  | [Why can't I run this?]                            |  |
|  +----------------------------------------------------+  |
+----------------------------------------------------------+
```

**Whisper (Audio) Tab**:
```
+----------------------------------------------------------+
|  Audio Models (Whisper)              [Filter v] [Search] |
|  --------------------------------------------------------|
|  +----------------------------------------------------+  |
|  | whisper-tiny                      [RECOMMENDED]    |  |
|  | Disk: 75 MB | RAM: 200 MB | Transcription: Fast    |  |
|  | Accuracy: Good for clear speech                    |  |
|  | [====] Runs well on your system         [Download] |  |
|  +----------------------------------------------------+  |
|  | whisper-small                                      |  |
|  | Disk: 500 MB | RAM: 1 GB | Transcription: Medium   |  |
|  | Accuracy: Better for accents and noise             |  |
|  | [====] Runs well on your system         [Download] |  |
|  +----------------------------------------------------+  |
|  | whisper-large-v3                                   |  |
|  | Disk: 3 GB | RAM: 6 GB | Transcription: Slower     |  |
|  | Accuracy: Best, handles difficult audio            |  |
|  | [=== ] Will run, transcription may lag  [Download] |  |
|  +----------------------------------------------------+  |
+----------------------------------------------------------+
```

### Hardware Compatibility Indicators

Visual system for showing model compatibility:

| Indicator | Meaning | Guidance |
|-----------|---------|----------|
| `[====]` Green | Runs well | Recommended for your system |
| `[=== ]` Yellow | Will run, may be slower | Usable, expect reduced speed |
| `[==  ]` Orange | Will run slowly | Consider a smaller model |
| `[    ]` Red | Won't fit | Insufficient RAM or storage |

**Compatibility calculation**:
- Detect available RAM, CPU cores, and storage
- Compare against model requirements (RAM for inference, disk for storage)
- Estimate tok/s based on CPU benchmark and model size
- Show clear recommendation based on user's specific hardware

**Model card details**:
- Model name, family, version (sourced from Hugging Face)
- Size on disk and RAM requirements for inference
- Estimated performance on user's specific hardware
- Compatibility indicator with explanation
- Quantization options (Q4_K_M, Q5_K_M, Q8_0) with size/quality tradeoffs
- Best-use tags (chat, code, reasoning, fast, etc.)
- License and provenance information
- Download progress with pause/resume (via Mullama)

**Model lifecycle actions**:
- **Download**: Fetch from Hugging Face via Mullama, verify integrity
- **Activate**: Set as current chat model
- **Benchmark**: Run local performance test, update estimated tok/s
- **Update**: Check for newer versions or better quantizations
- **Remove**: Delete model files, reclaim storage
- **Set as default**: Use for new chats

### Resource Guidance

**Before download**:
```
+----------------------------------------------------------+
|  Download llama-3.3-7b-Q4_K_M?                           |
|  --------------------------------------------------------|
|  This model requires:                                    |
|    - 4.7 GB disk space (you have 45 GB free)            |
|    - 8 GB RAM during inference (you have 16 GB)          |
|                                                          |
|  Expected performance on your system:                    |
|    - Speed: ~10 tok/s (moderate)                         |
|    - First response: ~3 seconds                          |
|                                                          |
|  [!] This is a larger model. For faster responses,       |
|      consider llama-3.2-3b (18 tok/s on your system).   |
|                                                          |
|  [Download Anyway]                    [See Alternatives] |
+----------------------------------------------------------+
```

**During inference** (status bar):

GPU system:
```
+----------------------------------------------------------+
| Model: llama-3.2-3b | VRAM: 4.1/12 GB | GPU | 85 tok/s   |
+----------------------------------------------------------+
```

CPU-only system:
```
+----------------------------------------------------------+
| Model: llama-3.2-3b | RAM: 4.1/16 GB | CPU | 18 tok/s    |
+----------------------------------------------------------+
```

**Performance warning** (when running slow):
```
+----------------------------------------------------------+
|  [!] Running slower than expected (5 tok/s)              |
|  Other applications may be using memory.                 |
|  [Switch to faster model] [Ignore] [Don't show again]   |
+----------------------------------------------------------+
```

---

## Tools

Tools extend clowd's capabilities beyond local inference. They are powered by the **Model Context Protocol (MCP)**, enabling a standardized way for models to interact with external systems.

Tools run on-demand when the model determines they're needed, or when explicitly triggered by the user. Only models that support function calling (tool use) can invoke MCP tools automatically.

### Built-in Tools (via MCP)

| Tool | MCP Server | Description | Requires Network |
|------|------------|-------------|------------------|
| Web Search | `web-search` | Search the internet for current information | Yes |
| Calculator | `calculator` | Precise mathematical calculations | No |
| Code Interpreter | `code-interpreter` | Execute Python in sandboxed environment | No |
| Document Search | `clowd-docs` | Search ingested local documents | No |
| URL Fetch | `fetch` | Retrieve and parse web page content | Yes |
| File System | `filesystem` | Read/write local files | No |
| Shell | `shell` | Execute shell commands (with confirmation) | No |

### Custom MCP Servers

Users can add any MCP-compatible server to extend capabilities:
- GitHub (`@modelcontextprotocol/server-github`)
- PostgreSQL (`@modelcontextprotocol/server-postgres`)
- Slack (`@modelcontextprotocol/server-slack`)
- Google Drive (`@modelcontextprotocol/server-gdrive`)
- And many more from the MCP ecosystem

### Web Search Tool

Integrates web search to augment local knowledge with current information.

```
+----------------------------------------------------------+
|  User: What are the latest Rust 2025 edition features?   |
|                                                          |
|  [Web Search: "Rust 2025 edition features"]              |
|  +----------------------------------------------------+  |
|  | Searching... 3 results found                       |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Assistant: Based on web search results, the Rust 2025   |
|  edition includes...                                     |
|                                                          |
|  Sources:                                                |
|  [1] blog.rust-lang.org/2025/...                        |
|  [2] doc.rust-lang.org/edition-guide/...                |
|  [3] reddit.com/r/rust/...                              |
+----------------------------------------------------------+
```

**Web search behavior**:
- Model decides when to search based on query (recency, current events, etc.)
- User can force search with `/search` command or [Web] button
- Results shown inline with expandable sources
- Search provider configurable (default: privacy-respecting option)
- Caches results to reduce redundant queries
- Clear indicator when response includes web data

**Settings**:
```
+----------------------------------------------------------+
|  Web Search Settings                                     |
|  --------------------------------------------------------|
|  [ x ] Enable web search                                 |
|  [ x ] Auto-search for current events and recent topics  |
|  [   ] Always ask before searching                       |
|                                                          |
|  Search Provider: [DuckDuckGo v]                         |
|  Results per query: [5 v]                                |
|                                                          |
|  Privacy:                                                |
|  [ x ] Strip tracking parameters from URLs               |
|  [ x ] Use anonymous search when available               |
+----------------------------------------------------------+
```

### Tool Indicators in Chat

```
+----------------------------------------------------------+
|  User: Calculate compound interest on $10,000 at 5%      |
|        for 10 years, then search for current savings     |
|        account rates.                                    |
|                                                          |
|  [Calculator]  10000 * (1 + 0.05)^10 = $16,288.95       |
|  [Web Search]  "best savings account rates 2025"         |
|                                                          |
|  Assistant: The compound interest calculation shows...   |
|  Current top savings rates from my web search...         |
+----------------------------------------------------------+
```

---

## Multimodal Input

### Image Input

Support for image understanding via vision-capable models.

```
+----------------------------------------------------------+
|  Input Area                                              |
|  +----------------------------------------------------+  |
|  | +--------+                                         |  |
|  | | [IMG]  |  What's in this screenshot?             |  |
|  | | error  |                                         |  |
|  | +--------+                                         |  |
|  +----------------------------------------------------+  |
|  [+] [Image] [Mic] [Docs] [Web]                  [Send]  |
+----------------------------------------------------------+
```

**Image input methods**:
- Click [Image] button to browse files
- Drag and drop images into input area
- Paste from clipboard (Cmd+V)
- Screenshot capture (Cmd+Shift+S)

**Supported formats**: PNG, JPEG, GIF, WebP, BMP

**Use cases**:
- Explain error screenshots
- Describe diagrams or charts
- Extract text from images (OCR)
- Analyze UI designs
- Read handwritten notes

**Image handling**:
- Thumbnail preview in input area
- Multiple images per message supported
- Images stored locally, never uploaded
- Automatic resizing for model context limits
- Vision model auto-selected when image attached

### Audio Input

Voice input for hands-free interaction.

```
+----------------------------------------------------------+
|  Input Area                                              |
|  +----------------------------------------------------+  |
|  |  [Recording... 0:05]              [Stop] [Cancel]  |  |
|  +----------------------------------------------------+  |
|  [+] [Image] [Mic] [Docs] [Web]                  [Send]  |
+----------------------------------------------------------+

After recording:
+----------------------------------------------------------+
|  +----------------------------------------------------+  |
|  | [Audio: 0:12]  "Explain how authentication works"  |  |
|  |                [Play] [Re-record] [Edit text]      |  |
|  +----------------------------------------------------+  |
+----------------------------------------------------------+
```

**Audio input methods**:
- Click [Mic] button to start recording
- Hold spacebar for push-to-talk (configurable)
- Keyboard shortcut (Cmd+Shift+A)

**Transcription**:
- Local speech-to-text via Whisper model
- Real-time transcription preview while recording
- Edit transcribed text before sending
- Language auto-detection or manual selection

**Audio settings**:
```
+----------------------------------------------------------+
|  Audio Input Settings                                    |
|  --------------------------------------------------------|
|  [ x ] Enable voice input                                |
|  Input device: [Default Microphone v]                    |
|                                                          |
|  Transcription model: [whisper-small v]                  |
|  Language: [Auto-detect v]                               |
|                                                          |
|  Behavior:                                               |
|  ( ) Click to record, click to stop                      |
|  (x) Hold spacebar to record (push-to-talk)              |
|  [   ] Auto-send after silence detected                  |
+----------------------------------------------------------+
```

**Audio model management**:
- Whisper models available in Model Hub under "Audio" tab
- Options: whisper-tiny (75MB), whisper-small (500MB), whisper-medium (1.5GB)
- Trade-off between speed and accuracy
- Runs locally, no cloud transcription

---

## Key Features (Inspired by Claude & ChatGPT)

### Projects (from Claude)
- Group conversations by topic or workflow
- Per-project custom instructions (system prompt)
- Per-project document collections
- 200K+ effective context via retrieval

### Artifacts/Workspace (from Claude)
- Side panel for generated content
- Persistent across conversation
- Multiple artifacts per session
- Code execution for safe operations (display, simple scripts)

### Memory (from ChatGPT)
- Learn preferences from conversations
- Explicit "Remember this" command
- Memory management UI (view, edit, delete memories)
- Per-project and global memories

### Conversation Forking (from Claude)
- Edit any previous message to branch conversation
- Visual indicator for branched conversations
- Easy navigation between branches

### Streaming with Stop (from ChatGPT)
- Real-time token streaming
- Prominent stop button during generation
- Resume or regenerate after stopping

### Source Citations (from both)
- Inline citations when using retrieved documents
- Expandable source preview
- Click to open full document

---

## Developer Features

### Command Palette (Cmd+K / Ctrl+K)
Quick access to all actions:
```
+----------------------------------------------+
|  > new chat                                  |
|    New Chat                           Cmd+N  |
|    New Chat in Project...             Cmd+P  |
|    Search Documents                   Cmd+F  |
|    Switch Model                       Cmd+M  |
|    Open Model Hub                Cmd+Shift+M |
|    Open Settings                      Cmd+,  |
|    Toggle Workspace Panel             Cmd+B  |
|    Toggle Web Search             Cmd+Shift+W |
|    Start Voice Input             Cmd+Shift+A |
|    Capture Screenshot            Cmd+Shift+S |
|    Export Conversation                Cmd+E  |
+----------------------------------------------+
```

### Keyboard Shortcuts
| Action | Shortcut |
|--------|----------|
| New chat | Cmd+N |
| Search documents | Cmd+F |
| Command palette | Cmd+K |
| Toggle sidebar | Cmd+B |
| Focus input | Cmd+L |
| Stop generation | Escape |
| Regenerate | Cmd+Shift+R |
| Copy last response | Cmd+Shift+C |
| Next/prev conversation | Cmd+[ / Cmd+] |
| Switch model | Cmd+M |
| Open Model Hub | Cmd+Shift+M |
| Voice input | Cmd+Shift+A |
| Screenshot capture | Cmd+Shift+S |
| Toggle web search | Cmd+Shift+W |
| Paste image | Cmd+V |

### CLI Integration
```bash
# Quick query from terminal
clowd ask "What is the authentication flow?"

# Pipe input
cat error.log | clowd ask "Explain this error"

# Search documents
clowd search "JWT implementation"

# Start chat session
clowd chat --model llama-3.2-3b

# Export conversation
clowd export --format markdown --output chat.md

# Model management
clowd models list
clowd models download llama-3.2-3b
clowd models activate phi-3-mini
clowd models benchmark llama-3.2-3b
clowd models remove mistral-7b

# Web search from CLI
clowd ask --web "Latest news on Rust 2025 edition"

# Image input
clowd ask --image screenshot.png "Explain this error"

# Voice transcription
clowd transcribe audio.wav
```

### Local API (OpenAI-Compatible)

clowd exposes an OpenAI-compatible API on localhost, enabling integration with any tool that supports the OpenAI API format.

```bash
# Chat completions
curl http://localhost:7878/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "llama-3.2-3b",
    "messages": [{"role": "user", "content": "Hello!"}],
    "stream": true
  }'

# Generate embeddings
curl http://localhost:7878/v1/embeddings \
  -H "Content-Type: application/json" \
  -d '{
    "model": "nomic-embed-text",
    "input": "Document text to embed"
  }'

# List available models
curl http://localhost:7878/v1/models

# With API key (when network access enabled)
curl http://localhost:7878/v1/chat/completions \
  -H "Authorization: Bearer sk-clowd-xxxxx" \
  -H "Content-Type: application/json" \
  -d '{"model": "llama-3.2-3b", "messages": [...]}'
```

**Supported parameters**:
- `model`: Model ID (from `/v1/models`)
- `messages`: Array of chat messages
- `stream`: Enable streaming responses
- `temperature`, `top_p`, `max_tokens`: Sampling parameters
- `tools`: MCP tools for function calling (when model supports it)

**Use cases**:
- IDE extensions (Continue, Copilot alternatives)
- Custom scripts and automations
- Local development without cloud API costs
- Privacy-sensitive applications

### MCP Integration

Connect to Model Context Protocol servers for extended capabilities.

```bash
# MCP tools are automatically available via the API when configured
curl http://localhost:7878/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "llama-3.2-3b",
    "messages": [{"role": "user", "content": "Read my package.json"}],
    "tools": "auto"
  }'
```

MCP servers can be configured in Settings > MCP, or via config file:
```json
{
  "mcp_servers": {
    "filesystem": {
      "command": "npx",
      "args": ["-y", "@modelcontextprotocol/server-filesystem", "/home/user"]
    },
    "github": {
      "command": "npx",
      "args": ["-y", "@modelcontextprotocol/server-github"],
      "env": {"GITHUB_TOKEN": "..."}
    }
  }
}
```

---

## Accessibility

### Keyboard Navigation
- Full keyboard navigation without mouse
- Visible focus indicators
- Skip links for screen readers
- Arrow keys for list navigation

### Visual Accessibility
- WCAG 2.1 AA contrast ratios
- Respects system reduced-motion preference
- Scalable text (Cmd++ / Cmd+-)
- High contrast theme option

### Screen Reader Support
- Semantic HTML structure
- ARIA labels for interactive elements
- Live regions for streaming responses
- Announce completion status

---

## Performance Indicators

### Model Status Bar
Always visible, shows:
- Current model name and size
- Memory usage (e.g., "2.1 GB / 8 GB")
- Status: Ready | Loading | Generating
- Token throughput during generation (opt-in)

### Inference Feedback
- Streaming starts immediately (no "thinking" delay facade)
- Tokens/second shown in status bar
- Total generation time shown after completion
- Cold start time on first inference

---

## Differentiators from Cloud AI

| Aspect | Cloud (Claude/ChatGPT) | clowd |
|--------|------------------------|-------|
| Latency | Network dependent | Instant local |
| Privacy | Data sent to servers | Never leaves device |
| Offline | Requires internet | Fully offline |
| Cost | Subscription | One-time / free |
| Transparency | Black box | Show memory, throughput |
| Data ownership | On provider servers | Local SQLite, exportable |

### Visual Cues for Local-First
- **No connection indicator**: Absence of network status reinforces local nature
- **Hardware stats**: CPU/memory usage shows local execution
- **Instant responses**: Streaming starts immediately, no artificial delays
- **Export everything**: Prominent export options for data portability

---

## Onboarding Flow

### First Launch

**Step 1: Welcome**
```
+----------------------------------------------------------+
|                                                          |
|                    Welcome to clowd                      |
|                                                          |
|  A local AI assistant that runs entirely on your device. |
|  Your data never leaves your computer.                   |
|                                                          |
|  Let's set up the best experience for your system.       |
|                                                          |
|                                        [Get Started]     |
+----------------------------------------------------------+
```

**Step 2: System Detection**

With GPU:
```
+----------------------------------------------------------+
|  Analyzing your system...                                |
|  --------------------------------------------------------|
|                                                          |
|  [====================================] Done!            |
|                                                          |
|  Your System:                                            |
|  +----------------------------------------------------+  |
|  | CPU: AMD Ryzen 7 5800X (8 cores)                   |  |
|  | RAM: 32 GB                                          |  |
|  | GPU: NVIDIA RTX 4070 (12 GB VRAM)                  |  |
|  | Storage: 234 GB available                          |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Excellent! Your GPU can run 7B-13B models with         |
|  blazing fast inference (80+ tok/s).                     |
|                                                          |
|                                              [Continue]  |
+----------------------------------------------------------+
```

CPU-only / Apple Silicon:
```
+----------------------------------------------------------+
|  Analyzing your system...                                |
|  --------------------------------------------------------|
|                                                          |
|  [====================================] Done!            |
|                                                          |
|  Your System:                                            |
|  +----------------------------------------------------+  |
|  | CPU: Apple M2 (8 cores)                            |  |
|  | RAM: 16 GB (unified memory)                         |  |
|  | GPU: Apple M2 (integrated, Metal)                  |  |
|  | Storage: 234 GB available                          |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Great! Apple Silicon runs models efficiently using      |
|  Metal acceleration. 3B-7B models work great.            |
|                                                          |
|                                              [Continue]  |
+----------------------------------------------------------+
```

**Step 3: Model Recommendation**
```
+----------------------------------------------------------+
|  Choose your first model                                 |
|  --------------------------------------------------------|
|  Based on your system, we recommend:                     |
|                                                          |
|  +----------------------------------------------------+  |
|  | llama-3.2-3b                    [RECOMMENDED]      |  |
|  | Download: 2.1 GB | RAM: 4 GB                        |  |
|  | Expected speed: 18-22 tok/s on your system          |  |
|  | Best for: Fast, general-purpose chat                |  |
|  |                                          [Select]   |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Other options for your system:                          |
|  +----------------------------------------------------+  |
|  | phi-3-mini              Faster, smaller (1.8 GB)   |  |
|  | llama-3.3-7b-Q4         Smarter, slower (4.7 GB)   |  |
|  | qwen2.5-coder-3b        Optimized for code (1.9 GB)|  |
|  +----------------------------------------------------+  |
|                                                          |
|  [Browse all models]                                     |
+----------------------------------------------------------+
```

**Step 4: Download with Guidance**
```
+----------------------------------------------------------+
|  Downloading llama-3.2-3b                                |
|  --------------------------------------------------------|
|                                                          |
|  [=================>                    ] 45%            |
|  950 MB / 2.1 GB | 12 MB/s | ~1 min remaining           |
|                                                          |
|  While you wait:                                         |
|  - Models run 100% locally on your CPU                   |
|  - No internet needed after download                     |
|  - You can download more models anytime                  |
|                                                          |
|                                              [Cancel]    |
+----------------------------------------------------------+
```

**Step 5: Benchmark**
```
+----------------------------------------------------------+
|  Testing performance...                                  |
|  --------------------------------------------------------|
|                                                          |
|  Running benchmark on your system...                     |
|                                                          |
|  Results:                                                |
|  +----------------------------------------------------+  |
|  | Speed: 19 tok/s                    [Excellent]     |  |
|  | First token: 0.8 seconds                           |  |
|  | Memory usage: 4.1 GB                                |  |
|  +----------------------------------------------------+  |
|                                                          |
|  This model runs great on your system!                   |
|                                                          |
|                                        [Start Chatting]  |
+----------------------------------------------------------+
```

**Step 6: First Chat (Guided)**
```
+----------------------------------------------------------+
|  Model: llama-3.2-3b | RAM: 4.1/16 GB | Ready            |
|  --------------------------------------------------------|
|                                                          |
|  Try asking something! Here are some ideas:              |
|                                                          |
|  [Explain quantum computing simply]                      |
|  [Write a Python function to sort a list]                |
|  [What's a good recipe for pasta?]                       |
|                                                          |
|  +----------------------------------------------------+  |
|  |  Type a message...                            [>]  |  |
|  +----------------------------------------------------+  |
|  [+] [Image] [Mic]                               Cmd+K   |
+----------------------------------------------------------+
```

### Low-Resource System Onboarding

For systems with limited resources (e.g., 8 GB RAM):
```
+----------------------------------------------------------+
|  Your System:                                            |
|  +----------------------------------------------------+  |
|  | CPU: Intel i5-8250U (4 cores)                      |  |
|  | RAM: 8 GB                                           |  |
|  | Storage: 45 GB available                           |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Your system has limited RAM, but clowd can still work! |
|  We'll recommend smaller, optimized models.              |
|                                                          |
|  Recommended for your system:                            |
|  +----------------------------------------------------+  |
|  | phi-3-mini (1.8 GB)           ~12 tok/s           |  |
|  | Compact but capable. Great for quick tasks.        |  |
|  +----------------------------------------------------+  |
|                                                          |
|  Tips for best performance:                              |
|  - Close other applications while using clowd            |
|  - Smaller models = faster responses                     |
|  - You can upgrade models if you add more RAM            |
|                                                          |
+----------------------------------------------------------+
```

### Progressive Discovery
- Tooltips for new features
- "Did you know?" hints in empty states
- Keyboard shortcut hints in menus
- Feature discovery through command palette
- Model upgrade suggestions when hardware changes

---

## Visual Design Direction

### Typography
- System fonts for performance (SF Pro, Segoe UI, or Roboto depending on platform)
- Monospace for code (JetBrains Mono, Fira Code)
- Clear hierarchy: headings, body, captions

### Color
- Light and dark themes
- Neutral base with accent color for actions
- Semantic colors: success (green), warning (yellow), error (red)
- Syntax highlighting for code blocks

### Spacing
- Consistent 8px grid
- Generous whitespace in chat bubbles
- Compact mode option for information density

### Motion
- Subtle transitions (150-200ms)
- Respect reduced-motion preferences
- Streaming text without jarring effects
