export interface ChatSession {
  id: string
  title: string
  updatedAt: string
  isActive: boolean
}

export interface ToolInvocation {
  name: string
  arguments: unknown
  status: 'running' | 'ok' | 'error'
  content?: string
}

export interface ChatMessage {
  id: number
  role: 'user' | 'assistant' | 'system'
  content: string
  createdAt: string
  isStreaming?: boolean
  toolCalls?: ToolInvocation[]
}

export interface Attachment {
  vision?: { projector: string; modelPath: string }
  path: string
  name: string
  size: string
  format: string
}

// Chat attachment for sending to backend
export type AttachmentType = 'document' | 'image'

export interface ChatAttachment {
  projector?: string
  modelPath?: string
  filePath: string
  attachmentType: AttachmentType
  useVision: boolean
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
