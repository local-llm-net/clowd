import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type {
  ChatSession,
  ChatMessage,
  Attachment,
  ChatAttachment,
  RagContextItem,
  TokenEvent,
  ToolInvocation,
} from '@/types'
import { useAppStore } from './app'
import { useToastStore } from './toast'
import { notify } from '@/services/notifications'
import { isWindows, windowsError } from '@/services/windows'
import { useModelsStore } from './models'

// Module-level guard so listeners are only ever registered once, no matter how
// many times a /chat view mounts. Also holds the teardown fns.
let listenersReady = false
let unlistenFns: UnlistenFn[] = []

// Monotonically decreasing counter for optimistic (client-only) message ids.
// Backend ids are non-negative, so negative ids never collide with them.
let nextTempId = -1

export const useChatStore = defineStore('chat', () => {
  const appStore = useAppStore()

  // State
  const sessions = ref<ChatSession[]>([])
  const currentSessionId = ref<string | null>(null)
  const messages = ref<ChatMessage[]>([])
  const inputText = ref('')
  const isGenerating = ref(false)
  const tokensPerSecond = ref(0)
  const totalTokens = ref(0)
  const ragEnabled = ref(false)
  const ragContext = ref<RagContextItem[]>([])
  const pendingAttachments = ref<Attachment[]>([])
  const streamingMessageId = ref<number | null>(null)
  const isLoading = ref(false)

  // Streaming-rate tracking
  let generationStartMs = 0
  let stopped = false
  let lastRateUpdateMs = 0

  // Computed
  const currentSession = computed(() =>
    sessions.value.find((s) => s.id === currentSessionId.value)
  )

  const hasActiveSession = computed(() => currentSessionId.value !== null)

  // Actions
  async function loadSessions() {
    isLoading.value = true
    try {
      sessions.value = await invoke<ChatSession[]>('get_sessions', { limit: 100 })
    } catch (error) {
      console.error('Failed to load sessions:', error)
    } finally {
      isLoading.value = false
    }
  }

  async function createSession(): Promise<ChatSession> {
    try {
      const session = await invoke<ChatSession>('create_session')
      sessions.value.unshift(session)
      await selectSession(session.id)
      return session
    } catch (error) {
      console.error('Failed to create session:', error)
      throw error
    }
  }

  async function selectSession(id: string) {
    // Deactivate previous session
    sessions.value.forEach((s) => (s.isActive = false))

    // Activate new session
    const session = sessions.value.find((s) => s.id === id)
    if (session) {
      session.isActive = true
      currentSessionId.value = id

      // Load messages for this session
      try {
        messages.value = await invoke<ChatMessage[]>('get_session_messages', {
          sessionId: id,
        })
      } catch (error) {
        console.error('Failed to load messages:', error)
        messages.value = []
      }
    }
  }

  async function deleteSession(id: string) {
    try {
      await invoke('delete_session', { sessionId: id })
      sessions.value = sessions.value.filter((s) => s.id !== id)

      if (currentSessionId.value === id) {
        currentSessionId.value = null
        messages.value = []
      }
    } catch (error) {
      console.error('Failed to delete session:', error)
      throw error
    }
  }

  async function renameSession(id: string, title: string) {
    try {
      await invoke('rename_session', { sessionId: id, title })
      const session = sessions.value.find((s) => s.id === id)
      if (session) {
        session.title = title
      }
    } catch (error) {
      console.error('Failed to rename session:', error)
      throw error
    }
  }

  async function sendMessage() {
    if (isWindows && useModelsStore().loadingModelId) return
    if (!inputText.value.trim() || !currentSessionId.value || isGenerating.value) {
      return
    }

    const content = inputText.value.trim()
    const attachments = [...pendingAttachments.value]
    if (isWindows && attachments.some(a => a.vision)) {
      if (attachments.length !== 1 || attachments[0].vision?.modelPath !== useModelsStore().loadedModelId) {
        useToastStore().error('Use one picture and choose a projector for the current model.')
        return
      }
    }
    inputText.value = ''
    pendingAttachments.value = []

    // Build display content with attachment indicator
    let displayContent = content
    if (attachments.length > 0) {
      const names = attachments.map(a => a.name).join(', ')
      displayContent = `${content}\n\n[Attachments: ${names}]`
    }

    // Add user message to UI immediately
    const tempUserId = nextTempId--
    const userMessage: ChatMessage = {
      id: tempUserId,
      role: 'user',
      content: displayContent,
      createdAt: new Date().toISOString(),
    }
    messages.value.push(userMessage)

    // Create assistant message placeholder BEFORE calling backend
    const tempAssistantId = nextTempId--
    const assistantMessage: ChatMessage = {
      id: tempAssistantId,
      role: 'assistant',
      content: '',
      createdAt: new Date().toISOString(),
      isStreaming: true,
    }
    messages.value.push(assistantMessage)

    isGenerating.value = true
    tokensPerSecond.value = 0
    totalTokens.value = 0
    generationStartMs = performance.now()
    stopped = false
    lastRateUpdateMs = generationStartMs
    appStore.setStatus('Generating...')

    try {
      // Note: when useRag is true the backend performs retrieval itself before
      // generating, so we don't run a separate client-side retrieve_context here.
      let assistantId: number

      if (attachments.length > 0) {
        // Convert attachments to backend format
        const chatAttachments: ChatAttachment[] = attachments.map(att => ({
          filePath: att.path,
          attachmentType: isImageFile(att.format) ? 'image' : 'document',
          useVision: isWindows && !!att.vision,
          ...att.vision,
        }))

        // Send with attachments
        assistantId = await invoke<number>('send_message_with_attachments', {
          sessionId: currentSessionId.value,
          content,
          attachments: chatAttachments,
          useRag: ragEnabled.value,
        })
      } else {
        // Send without attachments
        assistantId = await invoke<number>('send_message', {
          sessionId: currentSessionId.value,
          content,
          useRag: ragEnabled.value,
        })
      }

      // Update the assistant message with the real ID from backend
      assistantMessage.id = assistantId
      streamingMessageId.value = assistantId

      // Name a fresh conversation after its first message.
      const session = currentSession.value
      if (session && session.title === 'New Chat') {
        const flat = content.replace(/\s+/g, ' ').trim()
        const title = flat.length > 48 ? `${flat.slice(0, 47).trimEnd()}…` : flat
        if (title) void renameSession(session.id, title).catch(() => {})
      }
    } catch (error) {
      console.error('Failed to send message:', error)
      // Roll back the optimistic user + assistant messages and restore the
      // prompt so the user doesn't lose what they typed.
      messages.value = messages.value.filter(
        (m) => m.id !== tempAssistantId && m.id !== tempUserId
      )
      inputText.value = content
      pendingAttachments.value = attachments
      isGenerating.value = false
      streamingMessageId.value = null
      appStore.setStatus('Generation failed')
      const toastStore = useToastStore()
      toastStore.error(windowsError(error, 'Failed to send message'))
    }
  }

  // Helper to detect image files
  function isImageFile(format: string): boolean {
    const imageFormats = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'tiff']
    return imageFormats.includes(format.toLowerCase())
  }

  async function stopGeneration() {
    stopped = true
    try {
      await invoke('stop_generation')
    } catch (error) {
      console.error('Failed to stop generation:', error)
    } finally {
      // Finalize the streaming message so its blinking cursor clears and all
      // streaming flags reset.
      finishGeneration(streamingMessageId.value ?? -1)
    }
  }

  function appendToken(messageId: number, token: string) {
    // Find the message by ID, or fall back to the last streaming message
    let message = messages.value.find((m) => m.id === messageId)
    if (!message) {
      // Find any streaming assistant message
      message = messages.value.find((m) => m.role === 'assistant' && m.isStreaming)
    }
    if (message) {
      message.content += token
      totalTokens.value++

      // Update tok/s readout at most every 250ms to avoid render thrash.
      const now = performance.now()
      if (now - lastRateUpdateMs > 250) {
        const elapsedSec = Math.max((now - generationStartMs) / 1000, 0.001)
        tokensPerSecond.value = Math.round((totalTokens.value / elapsedSec) * 10) / 10
        lastRateUpdateMs = now
      }
    }
  }

  function finishGeneration(messageId: number, success = true) {
    const notifyWindows = success && !stopped && isGenerating.value
      && performance.now() - generationStartMs >= 10_000
    // Find the message by ID, or fall back to the last streaming message
    let message = messages.value.find((m) => m.id === messageId)
    if (!message) {
      message = messages.value.find((m) => m.role === 'assistant' && m.isStreaming)
    }
    if (message) {
      message.isStreaming = false
    }
    if (generationStartMs > 0) {
      const elapsedSec = Math.max((performance.now() - generationStartMs) / 1000, 0.001)
      tokensPerSecond.value = Math.round((totalTokens.value / elapsedSec) * 10) / 10
    }
    isGenerating.value = false
    streamingMessageId.value = null
    appStore.setStatus('Ready')

    // Notify if window is not focused
    if (!document.hasFocus() && (!isWindows || notifyWindows)) {
      notify('Response Ready', 'Your AI response is ready')
    }
  }

  async function regenerateLast() {
    if (isGenerating.value || (isWindows && useModelsStore().loadingModelId)) return
    // Find last user message
    let lastUser: ChatMessage | undefined
    for (let i = messages.value.length - 1; i >= 0; i--) {
      if (messages.value[i].role === 'user') {
        lastUser = messages.value[i]
        break
      }
    }
    if (!lastUser) {
      const toastStore = useToastStore()
      toastStore.info('Nothing to regenerate yet')
      return
    }
    if (isWindows && lastUser.content.includes('\n\n[Attachments: ')) {
      useToastStore().info('Attach the file again to ask another question about it.')
      return
    }
    // Drop the last user message AND everything after it; sendMessage() will
    // re-push a fresh user message, so slicing before it avoids a duplicate.
    const lastUserIdx = messages.value.lastIndexOf(lastUser)
    messages.value = messages.value.slice(0, lastUserIdx)
    inputText.value = lastUser.content
    await sendMessage()
  }

  function toggleRag() {
    ragEnabled.value = !ragEnabled.value
    if (!ragEnabled.value) {
      ragContext.value = []
    }
  }

  function addAttachment(attachment: Attachment) {
    // Avoid duplicates
    if (!pendingAttachments.value.find(a => a.path === attachment.path)) {
      pendingAttachments.value.push(attachment)
    }
  }

  function removeAttachment(path: string) {
    pendingAttachments.value = pendingAttachments.value.filter(a => a.path !== path)
  }

  function clearAttachments() {
    pendingAttachments.value = []
  }

  function clearRagContext() {
    ragContext.value = []
  }

  // Setup event listeners. Idempotent: subsequent calls (e.g. re-visiting the
  // /chat view) are no-ops so tokens are never duplicated and listeners never
  // leak.
  async function setupListeners() {
    if (listenersReady) return
    listenersReady = true

    unlistenFns.push(
      await listen<TokenEvent>('chat:token', (event) => {
        const { messageId, token, isDone } = event.payload
        if (isDone) {
          finishGeneration(streamingMessageId.value ?? messageId)
        } else {
          appendToken(streamingMessageId.value ?? messageId, token)
        }
      })
    )

    unlistenFns.push(
      await listen<{ messageId: number; error: string }>('chat:error', (event) => {
        console.error('Generation error:', event.payload.error)
        finishGeneration(event.payload.messageId, false)
        appStore.setStatus('Generation failed')
        const toastStore = useToastStore()
        toastStore.error('Generation failed: ' + event.payload.error)
      })
    )

    unlistenFns.push(
      await listen<{ messageId: number; name: string; arguments: unknown }>(
        'chat:tool-call',
        (event) => {
          const { messageId, name, arguments: args } = event.payload
          const invocation: ToolInvocation = {
            name,
            arguments: args,
            status: 'running',
          }
          attachToolCall(messageId, invocation)
        }
      )
    )

    unlistenFns.push(
      await listen<{ messageId: number; name: string; ok: boolean; content: string }>(
        'chat:tool-result',
        (event) => {
          const { messageId, name, ok, content } = event.payload
          updateToolCallResult(messageId, name, ok, content)
        }
      )
    )
  }

  // Tear down all chat event listeners. Safe to call multiple times.
  function teardownListeners() {
    for (const fn of unlistenFns) fn()
    unlistenFns = []
    listenersReady = false
  }

  function attachToolCall(messageId: number, invocation: ToolInvocation) {
    let message = messages.value.find((m) => m.id === messageId)
    if (!message) {
      message = messages.value.find((m) => m.role === 'assistant' && m.isStreaming)
    }
    if (!message) return
    if (!message.toolCalls) message.toolCalls = []
    message.toolCalls.push(invocation)
  }

  function updateToolCallResult(
    messageId: number,
    name: string,
    ok: boolean,
    content: string
  ) {
    let message = messages.value.find((m) => m.id === messageId)
    if (!message) {
      message = messages.value.find((m) => m.role === 'assistant' && m.isStreaming)
    }
    if (!message || !message.toolCalls) return
    // Update the most recent running invocation of this name.
    for (let i = message.toolCalls.length - 1; i >= 0; i--) {
      const inv = message.toolCalls[i]
      if (inv.name === name && inv.status === 'running') {
        inv.status = ok ? 'ok' : 'error'
        inv.content = content
        return
      }
    }
  }

  return {
    // State
    sessions,
    currentSessionId,
    messages,
    inputText,
    isGenerating,
    tokensPerSecond,
    totalTokens,
    ragEnabled,
    ragContext,
    pendingAttachments,
    streamingMessageId,
    isLoading,
    // Computed
    currentSession,
    hasActiveSession,
    // Actions
    loadSessions,
    createSession,
    selectSession,
    deleteSession,
    renameSession,
    sendMessage,
    stopGeneration,
    regenerateLast,
    appendToken,
    finishGeneration,
    toggleRag,
    addAttachment,
    removeAttachment,
    clearAttachments,
    clearRagContext,
    setupListeners,
    teardownListeners,
  }
})
