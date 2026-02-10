export type ModelStatus = 'available' | 'downloading' | 'ready' | 'loading' | 'loaded' | 'failed'

export interface ModelInfo {
  id: string
  name: string
  size: string
  status: ModelStatus
  compatibility: string
  downloadProgress?: number
}

export interface DownloadProgress {
  modelId: string
  downloadedBytes: number
  totalBytes: number
  percentage: number
}

export interface CatalogModel {
  id: string
  name: string
  description: string
  size: string
  quantizations: string[]
}

// Model catalog from backend
export type ModelType = 'chat' | 'embedding' | 'vision' | 'coding'
export type SizeTier = 'tiny' | 'small' | 'medium' | 'large'
export type CompatibilityTier = 'runs_well' | 'may_be_slow' | 'wont_fit'

export interface CatalogModelInfo {
  ollamaName: string
  displayName: string
  modelType: ModelType
  sizeTier: SizeTier
  estimatedRamMb: number
  description: string
  isDefault: boolean
}

export interface ModelManagerStats {
  budget: number       // total RAM budget in bytes
  used: number         // currently used in bytes
  available: number    // available in bytes
  loadedCount: number  // number of loaded models
}

export interface LoadedModelInfo {
  modelType: ModelType
  name: string
  loadedAt: string
  sizeBytes: number
}

export interface DefaultModelConfig {
  chatModel: string
  embedModel: string
  autoLoad: boolean
}

// API Server types
export interface ApiServerStatus {
  running: boolean
  endpoint: string | null
  port: number
  host: string
  openaiEndpoint: string | null
  anthropicEndpoint: string | null
}

export interface ApiServerConfig {
  enabled: boolean
  port: number
  host: string
  apiKey: string | null
  enableCors: boolean
}

export interface ConnectionInstructions {
  cursor: CursorInstructions
  continueDev: ContinueInstructions
  vscode: VSCodeInstructions
  curlExample: string
}

export interface CursorInstructions {
  baseUrl: string
  apiKey: string
  model: string
}

export interface ContinueInstructions {
  configSnippet: string
}

export interface VSCodeInstructions {
  settings: string
}
