export interface ChatSession {
  id: string
  title: string
  updatedAt: string
  isActive: boolean
}

export interface ChatMessage {
  id: number
  role: 'user' | 'assistant' | 'system'
  content: string
  createdAt: string
  isStreaming?: boolean
}

export interface Attachment {
  path: string
  name: string
  size: string
  format: string
}

export interface RagContextItem {
  documentTitle: string
  chunkText: string
  score: number
  matchType: 'keyword' | 'semantic' | 'hybrid'
}

// Streaming events
export interface TokenEvent {
  messageId: number
  token: string
  isDone: boolean
}

export interface GenerationStats {
  tokensPerSecond: number
  totalTokens: number
}
