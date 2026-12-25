import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type {
  ModelInfo,
  DownloadProgress,
  CatalogModelInfo,
  ModelManagerStats,
  LoadedModelInfo,
  DefaultModelConfig,
  CompatibilityTier,
} from '@/types'
import { useAppStore } from './app'
import { useToastStore } from './toast'
import { notify } from '@/services/notifications'
import { isWindows, windowsError } from '@/services/windows'
import { useChatStore } from './chat'

export const useModelsStore = defineStore('models', () => {
  const appStore = useAppStore()

  // State
  const models = ref<ModelInfo[]>([])
  const loadedModelId = ref<string | null>(null)
  const loadingModelId = ref<string | null>(null)
  const downloadingModels = ref<Map<string, DownloadProgress>>(new Map())
  const isLoading = ref(false)
  let revision = 0
  const external = new Map<string, ModelInfo>()

  // New state for model manager
  const catalog = ref<CatalogModelInfo[]>([])
  const managerStats = ref<ModelManagerStats | null>(null)
  const loadedModels = ref<LoadedModelInfo[]>([])
  const defaultConfig = ref<DefaultModelConfig | null>(null)
  const pullingModels = ref<Set<string>>(new Set())

  // Computed
  const loadedModel = computed(() =>
    models.value.find((m) => m.id === loadedModelId.value)
  )

  // RAM budget computed properties
  const ramBudgetGb = computed(() => {
    if (!managerStats.value) return 0
    return managerStats.value.budget / (1024 * 1024 * 1024)
  })

  const ramUsedGb = computed(() => {
    if (!managerStats.value) return 0
    return managerStats.value.used / (1024 * 1024 * 1024)
  })

  const ramUsagePercent = computed(() => {
    if (!managerStats.value || managerStats.value.budget === 0) return 0
    return (managerStats.value.used / managerStats.value.budget) * 100
  })

  // Catalog models by type
  const chatModels = computed(() =>
    catalog.value.filter((m) => m.modelType === 'chat')
  )

  const embeddingModels = computed(() =>
    catalog.value.filter((m) => m.modelType === 'embedding')
  )

  const visionModels = computed(() =>
    catalog.value.filter((m) => m.modelType === 'vision')
  )

  // Actions
  async function loadModels() {
    const request = ++revision
    isLoading.value = true
    try {
      const local = await invoke<ModelInfo[]>('list_local_models')
      if (revision !== request) return
      if (isWindows) {
        for (const item of local) {
          if (item.compatibility === 'External GGUF') external.set(item.id, item)
        }
        for (const item of external.values()) {
          if (!local.some(m => m.id === item.id)) local.push({ ...item, status: 'ready' })
        }
      }
      models.value = local
      const current = local.find(m => m.status === 'loaded')
      loadedModelId.value = current?.id ?? null
      if (current) appStore.setModelLoaded(true, current.name)
    } catch (error) {
      console.error('Failed to load models:', error)
    } finally {
      if (revision === request) isLoading.value = false
    }
  }

  async function openGguf() {
    if (!isWindows || loadingModelId.value || useChatStore().isGenerating) return
    const { open } = await import('@tauri-apps/plugin-dialog')
    const id = await open({ title: 'Open a trusted chat or vision model', filters: [{name: 'GGUF model', extensions: ['gguf']}] })
    if (typeof id !== 'string') return
    const name = id.split(/[\\/]/).pop()?.replace(/\.gguf$/i, '') || 'GGUF'
    if (/mmproj/i.test(name)) {
      useToastStore().info('Open the model first. Choose its mmproj file in Chat when attaching an image.')
      return
    }
    const added = !models.value.some(m => m.id === id)
    if (added) models.value.push({ id, name, size: 'Local file', compatibility: 'External GGUF', status: 'ready' })
    try {
      await loadModel(id)
      if (loadedModelId.value === id) await loadModels()
    } finally {
      if (added && loadedModelId.value !== id) models.value = models.value.filter(m => m.id !== id)
    }
  }

  async function loadModel(modelId: string) {
    const toastStore = useToastStore()
    const model = models.value.find((m) => m.id === modelId)
    if (!model || loadingModelId.value || modelId === loadedModelId.value) return
    if (isWindows && useChatStore().isGenerating) {
      toastStore.info('Finish or stop the reply before switching models.')
      return
    }

    loadingModelId.value = modelId
    model.status = 'loading'
    appStore.setStatus('Loading model...')

    try {
      await invoke('load_model', { modelPath: modelId })
      revision++
      isLoading.value = false
      for (const item of models.value) {
        if (item.id === modelId) item.status = 'loaded'
        else if (item.status === 'loaded') item.status = 'ready'
      }
      loadedModelId.value = modelId
      model.status = 'loaded'
      appStore.setModelLoaded(true, model.name)
      appStore.setStatus('Ready')
      toastStore.success(`${model.name} loaded successfully`)
    } catch (error) {
      console.error('Failed to load model:', error)
      model.status = 'ready'
      appStore.setStatus(loadedModelId.value ? 'Ready' : 'Failed to load model')
      toastStore.error(windowsError(error, `Failed to load ${model.name}`))
      throw error
    } finally {
      loadingModelId.value = null
    }
  }

  async function unloadModel() {
    const toastStore = useToastStore()
    if (!loadedModelId.value || loadingModelId.value || (isWindows && useChatStore().isGenerating)) return
    loadingModelId.value = loadedModelId.value

    const model = models.value.find((m) => m.id === loadedModelId.value)
    const modelName = model?.name || 'Model'
    appStore.setStatus('Unloading model...')

    try {
      await invoke('unload_model')
      revision++
      isLoading.value = false
      for (const item of models.value) if (item.status === 'loaded') item.status = 'ready'
      if (model) {
        model.status = 'ready'
      }
      loadedModelId.value = null
      appStore.setModelLoaded(false)
      appStore.setStatus('Ready')
      toastStore.info(`${modelName} unloaded`)
    } catch (error) {
      console.error('Failed to unload model:', error)
      appStore.setStatus('Failed to unload model')
      toastStore.error('Failed to unload model')
      throw error
    } finally {
      loadingModelId.value = null
    }
  }

  async function downloadModel(modelId: string, quantization: string) {
    downloadingModels.value.set(modelId, {
      modelId,
      downloadedBytes: 0,
      totalBytes: 0,
      percentage: 0,
    })

    try {
      const localPath = await invoke<string>('download_model', {
        modelId,
        quantization,
      })

      // Refresh model list after download
      await loadModels()

      return localPath
    } catch (error) {
      console.error('Failed to download model:', error)
      throw error
    } finally {
      downloadingModels.value.delete(modelId)
    }
  }

  function updateDownloadProgress(progress: DownloadProgress) {
    downloadingModels.value.set(progress.modelId, progress)

    // Update model status if in list
    const model = models.value.find((m) => m.id === progress.modelId)
    if (model) {
      model.status = 'downloading'
      model.downloadProgress = progress.percentage
    }
  }

  // Load model catalog
  async function loadCatalog() {
    try {
      catalog.value = await invoke<CatalogModelInfo[]>('get_model_catalog')
    } catch (error) {
      console.error('Failed to load catalog:', error)
    }
  }

  // Load model manager stats
  async function loadManagerStats() {
    try {
      managerStats.value = await invoke<ModelManagerStats>('get_model_manager_stats')
      loadedModels.value = await invoke<LoadedModelInfo[]>('get_loaded_models')
    } catch (error) {
      console.error('Failed to load manager stats:', error)
    }
  }

  // Load default config
  async function loadDefaultConfig() {
    try {
      defaultConfig.value = await invoke<DefaultModelConfig>('get_default_model_config')
    } catch (error) {
      console.error('Failed to load default config:', error)
    }
  }

  // Save default config
  async function saveDefaultConfig(config: DefaultModelConfig) {
    try {
      await invoke('set_default_model_config', { config })
      defaultConfig.value = config
    } catch (error) {
      console.error('Failed to save default config:', error)
      throw error
    }
  }

  // Pull model from Ollama registry
  async function pullModel(ollamaName: string) {
    const toastStore = useToastStore()
    if (pullingModels.value.has(ollamaName)) return

    pullingModels.value.add(ollamaName)
    appStore.setStatus(`Pulling ${ollamaName}...`)

    try {
      await invoke('pull_ollama_model', { ollamaName })
      // Refresh models list after pull completes
      await loadModels()
      await loadManagerStats()
      appStore.setStatus('Ready')
      toastStore.success(`${ollamaName} downloaded successfully`)
      notify('Model Ready', `${ollamaName} has finished downloading`)
    } catch (error) {
      console.error('Failed to pull model:', error)
      appStore.setStatus('Pull failed')
      toastStore.error(`Failed to download ${ollamaName}`)
      throw error
    } finally {
      pullingModels.value.delete(ollamaName)
    }
  }

  // Get compatibility tier for a model
  function getCompatibilityTier(estimatedRamMb: number): CompatibilityTier {
    if (!managerStats.value) return 'runs_well'
    const budgetMb = managerStats.value.budget / (1024 * 1024)
    const percent = (estimatedRamMb / budgetMb) * 100
    if (percent > 80) return 'wont_fit'
    if (percent > 50) return 'may_be_slow'
    return 'runs_well'
  }

  // Check if a model is currently being pulled
  function isPulling(ollamaName: string): boolean {
    return pullingModels.value.has(ollamaName)
  }

  // Setup event listeners
  async function setupListeners() {
    await listen<DownloadProgress>('model:download', (event) => {
      updateDownloadProgress(event.payload)
    })
  }

  return {
    // State
    models,
    loadedModelId,
    loadingModelId,
    downloadingModels,
    isLoading,
    catalog,
    managerStats,
    loadedModels,
    defaultConfig,
    pullingModels,
    // Computed
    loadedModel,
    ramBudgetGb,
    ramUsedGb,
    ramUsagePercent,
    chatModels,
    embeddingModels,
    visionModels,
    // Actions
    loadModels,
    openGguf,
    loadModel,
    unloadModel,
    downloadModel,
    updateDownloadProgress,
    loadCatalog,
    loadManagerStats,
    loadDefaultConfig,
    saveDefaultConfig,
    pullModel,
    getCompatibilityTier,
    isPulling,
    setupListeners,
  }
})
