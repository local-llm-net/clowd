import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { SettingsData, SettingsTab } from '@/types'
import { defaultSettings } from '@/types/settings'
import { useToastStore } from './toast'
import { windowsError } from '@/services/windows'

export const useSettingsStore = defineStore('settings', () => {
  // State
  const currentTab = ref<SettingsTab>('inference')
  const data = ref<SettingsData>({ ...defaultSettings })
  const originalData = ref<SettingsData>({ ...defaultSettings })
  const isLoading = ref(false)
  const isSaving = ref(false)

  // Computed
  const hasUnsavedChanges = computed(() => {
    return JSON.stringify(data.value) !== JSON.stringify(originalData.value)
  })

  // Actions
  function setTab(tab: SettingsTab) {
    currentTab.value = tab
  }

  async function loadSettings() {
    isLoading.value = true
    try {
      const settings = await invoke<SettingsData>('get_settings')
      data.value = settings
      originalData.value = JSON.parse(JSON.stringify(settings))
    } catch (error) {
      console.error('Failed to load settings:', error)
    } finally {
      isLoading.value = false
    }
  }

  async function saveSettings() {
    const toastStore = useToastStore()
    isSaving.value = true
    try {
      await invoke('save_settings', { settings: data.value })
      originalData.value = JSON.parse(JSON.stringify(data.value))
      toastStore.success('Settings saved')
    } catch (error) {
      console.error('Failed to save settings:', error)
      toastStore.error(windowsError(error, 'Failed to save settings'))
      throw error
    } finally {
      isSaving.value = false
    }
  }

  async function resetSettings() {
    isLoading.value = true
    try {
      const settings = await invoke<SettingsData>('reset_settings')
      data.value = settings
      originalData.value = JSON.parse(JSON.stringify(settings))
    } catch (error) {
      console.error('Failed to reset settings:', error)
      const detail = windowsError(error, '')
      if (detail) useToastStore().error(detail)
      throw error
    } finally {
      isLoading.value = false
    }
  }

  /**
   * Remote access commands apply immediately; fold the server's view of the
   * remote settings and token into both the form and its saved copy so they
   * don't show up as unsaved changes (other unsaved edits are kept).
   */
  function syncRemote(remote: SettingsData['remote'], token: string) {
    for (const target of [data.value, originalData.value]) {
      target.remote = { ...remote }
      target.api.authToken = token
    }
  }

  function discardChanges() {
    data.value = JSON.parse(JSON.stringify(originalData.value))
  }

  function syncApiEnabled(enabled: boolean) {
    if (data.value.api.apiEnabled === originalData.value.api.apiEnabled) {
      data.value.api.apiEnabled = enabled
    }
    originalData.value.api.apiEnabled = enabled
  }

  function updateInference<K extends keyof SettingsData['inference']>(
    key: K,
    value: SettingsData['inference'][K]
  ) {
    data.value.inference[key] = value
  }

  function updateModels<K extends keyof SettingsData['models']>(
    key: K,
    value: SettingsData['models'][K]
  ) {
    data.value.models[key] = value
  }

  function updateChunking<K extends keyof SettingsData['chunking']>(
    key: K,
    value: SettingsData['chunking'][K]
  ) {
    data.value.chunking[key] = value
  }

  function updateRetrieval<K extends keyof SettingsData['retrieval']>(
    key: K,
    value: SettingsData['retrieval'][K]
  ) {
    data.value.retrieval[key] = value
  }

  function updateApi<K extends keyof SettingsData['api']>(
    key: K,
    value: SettingsData['api'][K]
  ) {
    data.value.api[key] = value
  }

  function updateAppearance<K extends keyof SettingsData['appearance']>(
    key: K,
    value: SettingsData['appearance'][K]
  ) {
    data.value.appearance[key] = value
  }

  function updateTools<K extends keyof SettingsData['tools']>(
    key: K,
    value: SettingsData['tools'][K]
  ) {
    data.value.tools[key] = value
  }

  function updatePrivacy<K extends keyof SettingsData['privacy']>(
    key: K,
    value: SettingsData['privacy'][K]
  ) {
    data.value.privacy[key] = value
  }

  return {
    // State
    currentTab,
    data,
    isLoading,
    isSaving,
    // Computed
    hasUnsavedChanges,
    savedThreads: computed(() => originalData.value.inference.nThreads),
    // Actions
    setTab,
    loadSettings,
    saveSettings,
    resetSettings,
    discardChanges,
    syncRemote,
    syncApiEnabled,
    savedInference: computed(() => originalData.value.inference),
    updateInference,
    updateModels,
    updateChunking,
    updateRetrieval,
    updateApi,
    updateAppearance,
    updateTools,
    updatePrivacy,
  }
})
