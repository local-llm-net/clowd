export type DocumentStatus = 'processing' | 'ready' | 'error'

export interface DocumentInfo {
  source?: string
  id: string
  title: string
  format: string
  size: string
  chunks: number
  addedAt: string
  status: DocumentStatus
  errorMessage?: string
  preview?: string
}

export interface ChunkInfo {
  id: string
  documentId: string
  text: string
  position: number
}

export interface SearchResult {
  documentId: string
  documentTitle: string
  chunkText: string
  score: number
  matchType: 'keyword' | 'semantic' | 'hybrid'
}

// Processing events
export interface ProcessingProgress {
  docId: string
  stage: 'parsing' | 'chunking' | 'embedding' | 'indexing'
  chunksProcessed: number
  totalChunks: number | null
}
