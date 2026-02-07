export type SettingsTab =
  | 'inference'
  | 'models'
  | 'storage'
  | 'chunking'
  | 'retrieval'
  | 'api'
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
    embeddingModelId: 'snowflake-arctic-embed-xs',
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
    apiPort: 3000,
    apiHost: '127.0.0.1',
  },
  appearance: {
    theme: 'dark',
    fontSize: 14,
  },
}
