// Re-export all types
export * from './chat'
export * from './documents'
export * from './models'
export * from './settings'
export * from './remote'

// System types
export interface SystemInfo {
  cpuName: string
  ramTotal: string
  ramAvailable: string
  gpuName: string
  storageAvailable: string
}

export interface LiveStats {
  cpuUsage: string
  ramUsage: string
  storageFree: string
}

// Common types
export interface AppStatus {
  modelLoaded: boolean
  currentModelName: string | null
  embeddingModelLoaded: boolean
  statusText: string
}
