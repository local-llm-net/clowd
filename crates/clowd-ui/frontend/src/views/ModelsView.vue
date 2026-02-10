<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useModelsStore } from '@/stores/models'
import { useSystemStore } from '@/stores/system'
import type { CompatibilityTier } from '@/types'

const modelsStore = useModelsStore()
const systemStore = useSystemStore()

const activeTab = ref<'local' | 'catalog'>('local')

onMounted(async () => {
  await Promise.all([
    modelsStore.loadModels(),
    modelsStore.loadCatalog(),
    modelsStore.loadManagerStats(),
    modelsStore.loadDefaultConfig(),
  ])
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

function getTierColor(tier: CompatibilityTier) {
  switch (tier) {
    case 'runs_well': return 'bg-success/20 text-success'
    case 'may_be_slow': return 'bg-warning/20 text-warning'
    case 'wont_fit': return 'bg-error/20 text-error'
  }
}

function getTierLabel(tier: CompatibilityTier) {
  switch (tier) {
    case 'runs_well': return 'Runs Well'
    case 'may_be_slow': return 'May Be Slow'
    case 'wont_fit': return "Won't Fit"
  }
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return '0 B'
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.floor(Math.log(bytes) / Math.log(k))
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i]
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

    <!-- RAM Budget -->
    <div class="card p-4 mb-4">
      <div class="flex items-center justify-between mb-2">
        <h2 class="text-sm font-medium text-text-secondary">RAM Budget</h2>
        <span class="text-xs text-text-secondary">
          {{ modelsStore.ramUsedGb.toFixed(2) }} / {{ modelsStore.ramBudgetGb.toFixed(2) }} GB
        </span>
      </div>
      <div class="h-2 bg-bg-tertiary rounded-full overflow-hidden">
        <div
          class="h-full transition-all duration-300"
          :class="modelsStore.ramUsagePercent > 80 ? 'bg-error' : modelsStore.ramUsagePercent > 50 ? 'bg-warning' : 'bg-accent'"
          :style="{ width: `${Math.min(modelsStore.ramUsagePercent, 100)}%` }"
        ></div>
      </div>
      <div v-if="modelsStore.loadedModels.length > 0" class="mt-3 flex flex-wrap gap-2">
        <div
          v-for="model in modelsStore.loadedModels"
          :key="model.name"
          class="text-xs px-2 py-1 rounded bg-accent/20 text-accent"
        >
          {{ model.name }} ({{ formatBytes(model.sizeBytes) }})
        </div>
      </div>
    </div>

    <!-- Tabs -->
    <div class="flex gap-2 mb-4">
      <button
        class="px-3 py-1.5 text-sm rounded-lg transition-colors"
        :class="activeTab === 'local' ? 'bg-accent text-white' : 'bg-bg-tertiary text-text-secondary hover:text-text-primary'"
        @click="activeTab = 'local'"
      >
        Local Models
      </button>
      <button
        class="px-3 py-1.5 text-sm rounded-lg transition-colors"
        :class="activeTab === 'catalog' ? 'bg-accent text-white' : 'bg-bg-tertiary text-text-secondary hover:text-text-primary'"
        @click="activeTab = 'catalog'"
      >
        Model Catalog
      </button>
    </div>

    <!-- Model List -->
    <div class="flex-1 overflow-y-auto">
      <!-- Local Models Tab -->
      <template v-if="activeTab === 'local'">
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
            <p class="text-sm mt-1">Pull models from the Catalog tab or add GGUF files to ~/.clowd/models/</p>
          </div>
        </div>
      </template>

      <!-- Catalog Tab -->
      <template v-else>
        <!-- Chat Models -->
        <div class="mb-6">
          <h3 class="text-sm font-medium text-text-secondary mb-3">Chat Models</h3>
          <div class="grid gap-3">
            <div
              v-for="model in modelsStore.chatModels"
              :key="model.ollamaName"
              class="card p-4"
            >
              <div class="flex items-center justify-between">
                <div class="flex-1 min-w-0">
                  <div class="flex items-center gap-2">
                    <span class="font-medium">{{ model.displayName }}</span>
                    <span
                      v-if="model.isDefault"
                      class="text-xs px-2 py-0.5 rounded bg-accent/20 text-accent"
                    >
                      Default
                    </span>
                    <span
                      class="text-xs px-2 py-0.5 rounded"
                      :class="getTierColor(modelsStore.getCompatibilityTier(model.estimatedRamMb))"
                    >
                      {{ getTierLabel(modelsStore.getCompatibilityTier(model.estimatedRamMb)) }}
                    </span>
                  </div>
                  <div class="text-xs text-text-secondary mt-1">
                    {{ model.description }}
                  </div>
                  <div class="text-xs text-text-secondary/60 mt-1">
                    ~{{ model.estimatedRamMb }} MB RAM | {{ model.ollamaName }}
                  </div>
                </div>
                <button
                  class="btn-primary text-sm ml-4"
                  :disabled="modelsStore.isPulling(model.ollamaName)"
                  @click="modelsStore.pullModel(model.ollamaName)"
                >
                  <template v-if="modelsStore.isPulling(model.ollamaName)">
                    <div class="w-4 h-4 border-2 border-white border-t-transparent rounded-full animate-spin"></div>
                  </template>
                  <template v-else>Pull</template>
                </button>
              </div>
            </div>
          </div>
        </div>

        <!-- Embedding Models -->
        <div class="mb-6">
          <h3 class="text-sm font-medium text-text-secondary mb-3">Embedding Models</h3>
          <div class="grid gap-3">
            <div
              v-for="model in modelsStore.embeddingModels"
              :key="model.ollamaName"
              class="card p-4"
            >
              <div class="flex items-center justify-between">
                <div class="flex-1 min-w-0">
                  <div class="flex items-center gap-2">
                    <span class="font-medium">{{ model.displayName }}</span>
                    <span
                      v-if="model.isDefault"
                      class="text-xs px-2 py-0.5 rounded bg-accent/20 text-accent"
                    >
                      Default
                    </span>
                  </div>
                  <div class="text-xs text-text-secondary mt-1">
                    {{ model.description }}
                  </div>
                  <div class="text-xs text-text-secondary/60 mt-1">
                    ~{{ model.estimatedRamMb }} MB RAM | {{ model.ollamaName }}
                  </div>
                </div>
                <button
                  class="btn-primary text-sm ml-4"
                  :disabled="modelsStore.isPulling(model.ollamaName)"
                  @click="modelsStore.pullModel(model.ollamaName)"
                >
                  <template v-if="modelsStore.isPulling(model.ollamaName)">
                    <div class="w-4 h-4 border-2 border-white border-t-transparent rounded-full animate-spin"></div>
                  </template>
                  <template v-else>Pull</template>
                </button>
              </div>
            </div>
          </div>
        </div>

        <!-- Vision Models -->
        <div v-if="modelsStore.visionModels.length > 0">
          <h3 class="text-sm font-medium text-text-secondary mb-3">Vision Models</h3>
          <div class="grid gap-3">
            <div
              v-for="model in modelsStore.visionModels"
              :key="model.ollamaName"
              class="card p-4"
            >
              <div class="flex items-center justify-between">
                <div class="flex-1 min-w-0">
                  <div class="flex items-center gap-2">
                    <span class="font-medium">{{ model.displayName }}</span>
                    <span
                      class="text-xs px-2 py-0.5 rounded"
                      :class="getTierColor(modelsStore.getCompatibilityTier(model.estimatedRamMb))"
                    >
                      {{ getTierLabel(modelsStore.getCompatibilityTier(model.estimatedRamMb)) }}
                    </span>
                  </div>
                  <div class="text-xs text-text-secondary mt-1">
                    {{ model.description }}
                  </div>
                  <div class="text-xs text-text-secondary/60 mt-1">
                    ~{{ model.estimatedRamMb }} MB RAM | {{ model.ollamaName }}
                  </div>
                </div>
                <button
                  class="btn-primary text-sm ml-4"
                  :disabled="modelsStore.isPulling(model.ollamaName)"
                  @click="modelsStore.pullModel(model.ollamaName)"
                >
                  <template v-if="modelsStore.isPulling(model.ollamaName)">
                    <div class="w-4 h-4 border-2 border-white border-t-transparent rounded-full animate-spin"></div>
                  </template>
                  <template v-else>Pull</template>
                </button>
              </div>
            </div>
          </div>
        </div>
      </template>
    </div>
  </div>
</template>
