import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type {
  ApiServerStatus,
  ApiServerConfig,
  ConnectionInstructions,
} from '@/types'
import { useAppStore } from './app'
import { useModelsStore } from './models'
import { useToastStore } from './toast'
import { notify } from '@/services/notifications'
import { isWindows } from '@/services/windows'
import { useSettingsStore } from './settings'

export const useCodingStore = defineStore('coding', () => {
  const appStore = useAppStore()
  const modelsStore = useModelsStore()

  // State
  const apiServerStatus = ref<ApiServerStatus | null>(null)
  const apiServerConfig = ref<ApiServerConfig | null>(null)
  const connectionInstructions = ref<ConnectionInstructions | null>(null)
  const isStartingServer = ref(false)
  const isStoppingServer = ref(false)

  // Computed - Coding models from the models store
  const codingModels = computed(() =>
    modelsStore.catalog.filter((m) => m.modelType === 'coding')
  )

  const isServerRunning = computed(() => apiServerStatus.value?.running ?? false)

  const openaiEndpoint = computed(() => apiServerStatus.value?.openaiEndpoint ?? null)
  const anthropicEndpoint = computed(() => apiServerStatus.value?.anthropicEndpoint ?? null)

  // Actions
  async function loadApiServerStatus() {
    try {
      apiServerStatus.value = await invoke<ApiServerStatus>('get_api_server_status')
    } catch (error) {
      console.error('Failed to load API server status:', error)
    }
  }

  async function loadApiServerConfig() {
    try {
      apiServerConfig.value = await invoke<ApiServerConfig>('get_api_server_config')
    } catch (error) {
      console.error('Failed to load API server config:', error)
    }
  }

  async function loadConnectionInstructions() {
    try {
      connectionInstructions.value = await invoke<ConnectionInstructions>('get_connection_instructions')
    } catch (error) {
      console.error('Failed to load connection instructions:', error)
    }
  }

  async function startApiServer() {
    const toastStore = useToastStore()
    if (isStartingServer.value) return

    isStartingServer.value = true
    appStore.setStatus('Starting API server...')

    try {
      apiServerStatus.value = await invoke<ApiServerStatus>('start_api_server')
      if (isWindows) {
        useSettingsStore().syncApiEnabled(true)
        await loadApiServerConfig()
      } else await loadConnectionInstructions()
      appStore.setStatus('API server running')
      toastStore.success('API server started')
      const port = apiServerStatus.value?.port ?? 11435
      notify('API Server', `Server is running on port ${port}`)
    } catch (error) {
      console.error('Failed to start API server:', error)
      appStore.setStatus('Failed to start API server')
      toastStore.error('Failed to start API server')
      throw error
    } finally {
      isStartingServer.value = false
    }
  }

  async function stopApiServer() {
    const toastStore = useToastStore()
    if (isStoppingServer.value) return

    isStoppingServer.value = true
    appStore.setStatus('Stopping API server...')

    try {
      await invoke('stop_api_server')
      if (isWindows) useSettingsStore().syncApiEnabled(false)
      await loadApiServerStatus()
      appStore.setStatus('API server stopped')
      toastStore.info('API server stopped')
    } catch (error) {
      console.error('Failed to stop API server:', error)
      appStore.setStatus('Failed to stop API server')
      toastStore.error('Failed to stop API server')
      throw error
    } finally {
      isStoppingServer.value = false
    }
  }

  async function updateApiServerConfig(config: ApiServerConfig) {
    try {
      await invoke('update_api_server_config', { config })
      apiServerConfig.value = config
      // Reload status in case server restarted
      await loadApiServerStatus()
    } catch (error) {
      console.error('Failed to update API server config:', error)
      throw error
    }
  }

  // Initialize - load all coding-related data
  async function initialize() {
    await Promise.all([
      loadApiServerStatus(),
      loadApiServerConfig(),
      modelsStore.loadCatalog(),
    ])

    // Load instructions if server is running
    if (!isWindows && apiServerStatus.value?.running) {
      await loadConnectionInstructions()
    }
  }

  return {
    // State
    apiServerStatus,
    apiServerConfig,
    connectionInstructions,
    isStartingServer,
    isStoppingServer,
    // Computed
    codingModels,
    isServerRunning,
    openaiEndpoint,
    anthropicEndpoint,
    // Actions
    loadApiServerStatus,
    loadApiServerConfig,
    loadConnectionInstructions,
    startApiServer,
    stopApiServer,
    updateApiServerConfig,
    initialize,
  }
})
