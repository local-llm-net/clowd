import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { ChatSession, ChatMessage, Attachment, ChatAttachment, RagContextItem, TokenEvent } from '@/types'
import { useAppStore } from './app'
import { useToastStore } from './toast'
import { notify } from '@/services/notifications'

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
    if (!inputText.value.trim() || !currentSessionId.value || isGenerating.value) {
      return
    }

    const content = inputText.value.trim()
    const attachments = [...pendingAttachments.value]
    inputText.value = ''
    pendingAttachments.value = []

    // Build display content with attachment indicator
    let displayContent = content
    if (attachments.length > 0) {
      const names = attachments.map(a => a.name).join(', ')
      displayContent = `${content}\n\n[Attachments: ${names}]`
    }

    // Add user message to UI immediately
    const userMessage: ChatMessage = {
      id: messages.value.length,
      role: 'user',
      content: displayContent,
      createdAt: new Date().toISOString(),
    }
    messages.value.push(userMessage)

    // Create assistant message placeholder BEFORE calling backend
    const tempAssistantId = -1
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
    appStore.setStatus('Generating...')

    try {
      // If RAG is enabled, retrieve context first
      if (ragEnabled.value) {
        ragContext.value = await invoke<RagContextItem[]>('retrieve_context', {
          query: content,
          topK: 5,
        })
      }

      let assistantId: number

      if (attachments.length > 0) {
        // Convert attachments to backend format
        const chatAttachments: ChatAttachment[] = attachments.map(att => ({
          filePath: att.path,
          attachmentType: isImageFile(att.format) ? 'image' : 'document',
          useVision: false, // OCR by default
        }))

        // Send with attachments
        assistantId = await invoke<number>('send_message_with_attachments', {
          sessionId: currentSessionId.value,
          content,
          attachments: chatAttachments,
          useRag: ragEnabled.value,
          maxTokens: 2048,
        })
      } else {
        // Send without attachments
        assistantId = await invoke<number>('send_message', {
          sessionId: currentSessionId.value,
          content,
          useRag: ragEnabled.value,
          maxTokens: 2048,
        })
      }

      // Update the assistant message with the real ID from backend
      assistantMessage.id = assistantId
      streamingMessageId.value = assistantId
    } catch (error) {
      console.error('Failed to send message:', error)
      messages.value = messages.value.filter((m) => m.id !== tempAssistantId)
      isGenerating.value = false
      appStore.setStatus('Generation failed')
      const toastStore = useToastStore()
      toastStore.error('Failed to send message')
    }
  }

  // Helper to detect image files
  function isImageFile(format: string): boolean {
    const imageFormats = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'tiff']
    return imageFormats.includes(format.toLowerCase())
  }

  async function stopGeneration() {
    try {
      await invoke('stop_generation')
      isGenerating.value = false
      appStore.setStatus('Ready')
    } catch (error) {
      console.error('Failed to stop generation:', error)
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
    }
  }

  function finishGeneration(messageId: number) {
    // Find the message by ID, or fall back to the last streaming message
    let message = messages.value.find((m) => m.id === messageId)
    if (!message) {
      message = messages.value.find((m) => m.role === 'assistant' && m.isStreaming)
    }
    if (message) {
      message.isStreaming = false
    }
    isGenerating.value = false
    streamingMessageId.value = null
    appStore.setStatus('Ready')

    // Notify if window is not focused
    if (!document.hasFocus()) {
      notify('Response Ready', 'Your AI response is ready')
    }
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

  // Setup event listeners
  async function setupListeners() {
    console.log('[ChatStore] Setting up event listeners...')

    await listen<TokenEvent>('chat:token', (event) => {
      console.log('[ChatStore] Received chat:token event:', event.payload)
      const { messageId, token, isDone } = event.payload

      if (isDone) {
        console.log('[ChatStore] Generation done for message:', messageId)
        finishGeneration(streamingMessageId.value ?? messageId)
      } else {
        console.log('[ChatStore] Appending token:', token, 'to message:', streamingMessageId.value ?? messageId)
        appendToken(streamingMessageId.value ?? messageId, token)
      }
    })

    await listen<{ messageId: number; error: string }>('chat:error', (event) => {
      console.error('Generation error:', event.payload.error)
      finishGeneration(event.payload.messageId)
      appStore.setStatus('Generation failed')
      const toastStore = useToastStore()
      toastStore.error('Generation failed: ' + event.payload.error)
    })

    console.log('[ChatStore] Event listeners set up successfully')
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
    appendToken,
    finishGeneration,
    toggleRag,
    addAttachment,
    removeAttachment,
    clearAttachments,
    clearRagContext,
    setupListeners,
  }
})
