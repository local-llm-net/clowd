import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { ModelInfo, DownloadProgress } from '@/types'
import { useAppStore } from './app'

export const useModelsStore = defineStore('models', () => {
  const appStore = useAppStore()

  // State
  const models = ref<ModelInfo[]>([])
  const loadedModelId = ref<string | null>(null)
  const loadingModelId = ref<string | null>(null)
  const downloadingModels = ref<Map<string, DownloadProgress>>(new Map())
  const isLoading = ref(false)

  // Computed
  const loadedModel = computed(() =>
    models.value.find((m) => m.id === loadedModelId.value)
  )

  // Actions
  async function loadModels() {
    isLoading.value = true
    try {
      models.value = await invoke<ModelInfo[]>('list_local_models')
      // Check if any model is currently loaded
      const loadedName = await invoke<string | null>('get_loaded_model')
      if (loadedName) {
        const model = models.value.find((m) => m.name === loadedName || m.id.includes(loadedName))
        if (model) {
          loadedModelId.value = model.id
          model.status = 'loaded'
          appStore.setModelLoaded(true, model.name)
        }
      }
    } catch (error) {
      console.error('Failed to load models:', error)
    } finally {
      isLoading.value = false
    }
  }

  async function loadModel(modelId: string) {
    const model = models.value.find((m) => m.id === modelId)
    if (!model) return

    loadingModelId.value = modelId
    model.status = 'loading'
    appStore.setStatus('Loading model...')

    try {
      await invoke('load_model', { modelPath: modelId })
      loadedModelId.value = modelId
      model.status = 'loaded'
      appStore.setModelLoaded(true, model.name)
      appStore.setStatus('Ready')
    } catch (error) {
      console.error('Failed to load model:', error)
      model.status = 'ready'
      appStore.setStatus('Failed to load model')
      throw error
    } finally {
      loadingModelId.value = null
    }
  }

  async function unloadModel() {
    if (!loadedModelId.value) return

    const model = models.value.find((m) => m.id === loadedModelId.value)
    appStore.setStatus('Unloading model...')

    try {
      await invoke('unload_model')
      if (model) {
        model.status = 'ready'
      }
      loadedModelId.value = null
      appStore.setModelLoaded(false)
      appStore.setStatus('Ready')
    } catch (error) {
      console.error('Failed to unload model:', error)
      appStore.setStatus('Failed to unload model')
      throw error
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
    // Computed
    loadedModel,
    // Actions
    loadModels,
    loadModel,
    unloadModel,
    downloadModel,
    updateDownloadProgress,
    setupListeners,
  }
})
