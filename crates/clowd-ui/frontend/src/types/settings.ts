export type SettingsTab =
  | 'inference'
  | 'models'
  | 'storage'
  | 'chunking'
  | 'retrieval'
  | 'api'
  | 'remote'
  | 'tools'
  | 'privacy'
  | 'appearance'

export interface InferenceSettings {
  preferGpu: boolean
  useMmap: boolean
  /** 0 = auto (physical performance cores) */
  nThreads: number
  defaultContextSize: number
  maxTokens: number
  batchSize: number
  temperature: number
  topP: number
  topK: number
  minP: number
  repeatPenalty: number
  flashAttention: boolean
  kvCacheType: 'q8_0' | 'f16'
}

export interface ModelsSettings {
  embeddingModelId: string
  customEmbeddingPath: string
  autoDownloadEmbedding: boolean
  lastChatModel: string
  autoLoadLastModel: boolean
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

/** Remote access (beta): phone companion over LAN / Tailscale. */
export interface RemoteSettings {
  enabled: boolean
  lan: boolean
  tailscale: boolean
  tailscaleHttps: boolean
}

export interface McpServerEntry {
  name: string
  command: string
  args: string[]
  env: Record<string, string>
  enabled: boolean
  /** Seconds to wait for each request (tools/call included). Unset means 30. */
  timeoutSecs?: number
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
  version: number
  inference: InferenceSettings
  models: ModelsSettings
  storage: StorageSettings
  chunking: ChunkingSettings
  retrieval: RetrievalSettings
  api: ApiSettings
  tools: ToolsSettings
  privacy: PrivacySettings
  appearance: AppearanceSettings
  remote: RemoteSettings
}

// Mirrors SettingsData::default() in src/commands/settings.rs (the backend
// is the source of truth; this is only the pre-load placeholder).
export const defaultSettings: SettingsData = {
  version: 2,
  inference: {
    preferGpu: true,
    useMmap: true,
    nThreads: 0,
    defaultContextSize: 8192,
    maxTokens: 2048,
    batchSize: 2048,
    temperature: 0.7,
    topP: 0.95,
    topK: 40,
    minP: 0.05,
    repeatPenalty: 1.0,
    flashAttention: true,
    kvCacheType: 'q8_0',
  },
  models: {
    embeddingModelId: 'potion-base-8M',
    customEmbeddingPath: '',
    autoDownloadEmbedding: true,
    lastChatModel: '',
    autoLoadLastModel: true,
  },
  storage: {
    sqliteFilename: 'clowd.db',
    duckdbFilename: 'analytics.duckdb',
    dataDirectory: '~/.clowd',
    modelsDirectory: '~/.clowd/models',
  },
  chunking: {
    chunkSize: 1000,
    chunkOverlap: 150,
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
    apiPort: 11435,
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
    offlineMode: false,
  },
  appearance: {
    theme: 'system',
    fontSize: 14,
  },
  remote: {
    enabled: false,
    lan: true,
    tailscale: true,
    tailscaleHttps: false,
  },
}
