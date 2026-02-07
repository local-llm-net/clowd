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
