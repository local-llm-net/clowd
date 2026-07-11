export type SettingsTab =
  | 'inference'
  | 'models'
  | 'storage'
  | 'chunking'
  | 'retrieval'
  | 'api'
  | 'tools'
  | 'privacy'
  | 'appearance'

export interface InferenceSettings {
  preferGpu: boolean
  useMmap: boolean
  nThreads: number
  defaultContextSize: number
  maxTokens: number
  batchSize: number
  temperature: number
  topP: number
  topK: number
}

export interface ModelsSettings {
  embeddingModelId: string
  customEmbeddingPath: string
  autoDownloadEmbedding: boolean
}

export interface StorageSettings {
  sqliteFilename: string
  duckdbFilename: string
  dataDirectory: string
  modelsDirectory: string
}

export interface ChunkingSettings {
  chunkSize: number
  chunkOverlap: number
  minChunkSize: number
}

export interface RetrievalSettings {
  keywordWeight: number
  semanticWeight: number
  retrievalTopK: number
  rrfK: number
}

export interface ApiSettings {
  apiEnabled: boolean
  apiPort: number
  apiHost: string
  authToken: string
  corsOrigins: string[]
}

export interface McpServerEntry {
  name: string
  command: string
  args: string[]
  env: Record<string, string>
  enabled: boolean
}

export interface ToolsSettings {
  mcpServers: McpServerEntry[]
  enableWebSearch: boolean
  braveApiKey: string
  enableCalculator: boolean
  enableFileTools: boolean
  maxToolTurns: number
}

export interface PrivacySettings {
  telemetryEnabled: boolean
  offlineMode: boolean
}

export interface AppearanceSettings {
  theme: 'dark' | 'light' | 'system'
  fontSize: number
}

export interface SettingsData {
  inference: InferenceSettings
  models: ModelsSettings
  storage: StorageSettings
  chunking: ChunkingSettings
  retrieval: RetrievalSettings
  api: ApiSettings
  tools: ToolsSettings
  privacy: PrivacySettings
  appearance: AppearanceSettings
}

export const defaultSettings: SettingsData = {
  inference: {
    preferGpu: true,
    useMmap: true,
    nThreads: 4,
    defaultContextSize: 4096,
    maxTokens: 2048,
    batchSize: 512,
    temperature: 0.7,
    topP: 0.9,
    topK: 40,
  },
  models: {
    embeddingModelId: 'potion-base-8M',
    customEmbeddingPath: '',
    autoDownloadEmbedding: true,
  },
  storage: {
    sqliteFilename: 'clowd.db',
    duckdbFilename: 'analytics.duckdb',
    dataDirectory: '~/.clowd',
    modelsDirectory: '~/.clowd/models',
  },
  chunking: {
    chunkSize: 512,
    chunkOverlap: 50,
    minChunkSize: 100,
  },
  retrieval: {
    keywordWeight: 0.5,
    semanticWeight: 0.5,
    retrievalTopK: 5,
    rrfK: 60,
  },
  api: {
    apiEnabled: false,
    apiPort: 11434,
    apiHost: '127.0.0.1',
    authToken: '',
    corsOrigins: ['http://localhost:*', 'http://127.0.0.1:*'],
  },
  tools: {
    mcpServers: [],
    enableWebSearch: false,
    braveApiKey: '',
    enableCalculator: true,
    enableFileTools: false,
    maxToolTurns: 5,
  },
  privacy: {
    telemetryEnabled: false,
    offlineMode: true,
  },
  appearance: {
    theme: 'dark',
    fontSize: 14,
  },
}
