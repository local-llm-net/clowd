import { defineStore } from 'pinia'
import { ref } from 'vue'

export const useAppStore = defineStore('app', () => {
  // State
  const statusText = ref('Ready')
  const modelLoaded = ref(false)
  const currentModelName = ref<string | null>(null)

  // Actions
  function setStatus(text: string) {
    statusText.value = text
  }

  function setModelLoaded(loaded: boolean, modelName?: string) {
    modelLoaded.value = loaded
    currentModelName.value = modelName ?? null
  }

  return {
    // State
    statusText,
    modelLoaded,
    currentModelName,
    // Actions
    setStatus,
    setModelLoaded,
  }
})
