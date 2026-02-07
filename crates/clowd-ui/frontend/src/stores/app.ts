import { defineStore } from 'pinia'
import { ref } from 'vue'

export type ViewName = 'chat' | 'documents' | 'models' | 'settings'

export const useAppStore = defineStore('app', () => {
  // State
  const currentView = ref<ViewName>('models')
  const statusText = ref('Ready')
  const modelLoaded = ref(false)
  const currentModelName = ref<string | null>(null)
  const embeddingModelLoaded = ref(false)

  // Actions
  function setView(view: ViewName) {
    currentView.value = view
  }

  function setStatus(text: string) {
    statusText.value = text
  }

  function setModelLoaded(loaded: boolean, modelName?: string) {
    modelLoaded.value = loaded
    currentModelName.value = modelName ?? null
  }

  function setEmbeddingLoaded(loaded: boolean) {
    embeddingModelLoaded.value = loaded
  }

  return {
    // State
    currentView,
    statusText,
    modelLoaded,
    currentModelName,
    embeddingModelLoaded,
    // Actions
    setView,
    setStatus,
    setModelLoaded,
    setEmbeddingLoaded,
  }
})
