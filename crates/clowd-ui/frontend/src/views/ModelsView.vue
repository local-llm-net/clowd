<script setup lang="ts">
import { onMounted } from 'vue'
import { useModelsStore } from '@/stores/models'
import { useSystemStore } from '@/stores/system'

const modelsStore = useModelsStore()
const systemStore = useSystemStore()

onMounted(async () => {
  await modelsStore.loadModels()
  modelsStore.setupListeners()
})

function getStatusColor(status: string) {
  switch (status) {
    case 'loaded': return 'text-success'
    case 'loading': return 'text-warning'
    case 'downloading': return 'text-info'
    case 'failed': return 'text-error'
    default: return 'text-text-secondary'
  }
}
</script>

<template>
  <div class="h-full flex flex-col p-4">
    <!-- Header -->
    <div class="flex items-center justify-between mb-4">
      <h1 class="text-xl font-semibold">Models</h1>
    </div>

    <!-- System Info -->
    <div class="card p-4 mb-4">
      <h2 class="text-sm font-medium mb-3 text-text-secondary">System Information</h2>
      <div v-if="systemStore.systemInfo" class="grid grid-cols-2 md:grid-cols-4 gap-4 text-sm">
        <div>
          <div class="text-text-secondary text-xs">CPU</div>
          <div class="truncate">{{ systemStore.systemInfo.cpuName }}</div>
        </div>
        <div>
          <div class="text-text-secondary text-xs">RAM</div>
          <div>{{ systemStore.systemInfo.ramTotal }} ({{ systemStore.systemInfo.ramAvailable }} free)</div>
        </div>
        <div>
          <div class="text-text-secondary text-xs">GPU</div>
          <div>{{ systemStore.systemInfo.gpuName }}</div>
        </div>
        <div>
          <div class="text-text-secondary text-xs">Storage</div>
          <div>{{ systemStore.systemInfo.storageAvailable }} free</div>
        </div>
      </div>
      <div v-else class="text-text-secondary">Loading system info...</div>
    </div>

    <!-- Model List -->
    <div class="flex-1 overflow-y-auto">
      <h2 class="text-sm font-medium mb-3 text-text-secondary">Local Models</h2>

      <div class="grid gap-3">
        <div
          v-for="model in modelsStore.models"
          :key="model.id"
          class="card p-4"
        >
          <div class="flex items-center justify-between">
            <div class="flex-1 min-w-0">
              <div class="flex items-center gap-2">
                <span class="font-medium truncate">{{ model.name }}</span>
                <span
                  v-if="model.status === 'loaded'"
                  class="text-xs px-2 py-0.5 rounded bg-success/20 text-success"
                >
                  Loaded
                </span>
              </div>
              <div class="text-xs text-text-secondary mt-1 flex items-center gap-3">
                <span>{{ model.size }}</span>
                <span :class="getStatusColor(model.status)">{{ model.status }}</span>
                <span>{{ model.compatibility }}</span>
              </div>

              <!-- Download Progress -->
              <div v-if="model.status === 'downloading' && model.downloadProgress !== undefined" class="mt-2">
                <div class="h-1.5 bg-bg-tertiary rounded-full overflow-hidden">
                  <div
                    class="h-full bg-accent transition-all duration-300"
                    :style="{ width: `${model.downloadProgress}%` }"
                  ></div>
                </div>
                <div class="text-xs text-text-secondary mt-1">
                  {{ model.downloadProgress.toFixed(1) }}%
                </div>
              </div>
            </div>

            <div class="flex items-center gap-2 ml-4">
              <template v-if="model.status === 'loaded'">
                <button
                  class="btn-secondary text-sm"
                  @click="modelsStore.unloadModel"
                >
                  Unload
                </button>
              </template>
              <template v-else-if="model.status === 'loading'">
                <div class="w-5 h-5 border-2 border-accent border-t-transparent rounded-full animate-spin"></div>
              </template>
              <template v-else-if="model.status === 'ready'">
                <button
                  class="btn-primary text-sm"
                  @click="modelsStore.loadModel(model.id)"
                >
                  Load
                </button>
              </template>
            </div>
          </div>
        </div>

        <div v-if="modelsStore.models.length === 0 && !modelsStore.isLoading" class="text-center py-12 text-text-secondary">
          <svg class="w-16 h-16 mx-auto mb-4 text-text-secondary/30" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M20 7l-8-4-8 4m16 0l-8 4m8-4v10l-8 4m0-10L4 7m8 4v10M4 7v10l8 4" />
          </svg>
          <p>No models found</p>
          <p class="text-sm mt-1">Add GGUF models to ~/.clowd/models/</p>
        </div>
      </div>
    </div>
  </div>
</template>
