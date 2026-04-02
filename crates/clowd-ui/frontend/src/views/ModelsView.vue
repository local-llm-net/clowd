<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useModelsStore } from '@/stores/models'
import { useSystemStore } from '@/stores/system'
import type { CompatibilityTier } from '@/types'
import Tooltip from '@/components/ui/Tooltip.vue'
import SkeletonLoader from '@/components/ui/SkeletonLoader.vue'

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

function getTierTooltip(tier: CompatibilityTier) {
  switch (tier) {
    case 'runs_well': return 'This model fits comfortably in your available memory'
    case 'may_be_slow': return 'This model may run slowly due to limited memory'
    case 'wont_fit': return "This model is too large for your available memory"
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

    <!-- Memory Usage -->
    <div class="card p-4 mb-4">
      <div class="flex items-center justify-between mb-2">
        <h2 class="text-sm font-medium text-text-secondary">Memory Usage</h2>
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
        class="px-3 py-1.5 text-sm rounded-lg transition-colors btn-press"
        :class="activeTab === 'local' ? 'bg-accent text-white' : 'bg-bg-tertiary text-text-secondary hover:text-text-primary'"
        @click="activeTab = 'local'"
      >
        Local Models
      </button>
      <button
        class="px-3 py-1.5 text-sm rounded-lg transition-colors btn-press"
        :class="activeTab === 'catalog' ? 'bg-accent text-white' : 'bg-bg-tertiary text-text-secondary hover:text-text-primary'"
        @click="activeTab = 'catalog'"
      >
        Model Catalog
      </button>
    </div>

    <!-- Model List -->
    <div class="flex-1 overflow-y-auto">
      <!-- Local Models Tab -->
      <Transition name="slide-fade" mode="out-in">
        <div v-if="activeTab === 'local'" key="local">
          <!-- Skeleton Loaders -->
          <div v-if="modelsStore.isLoading" class="grid gap-3">
            <SkeletonLoader variant="card" v-for="i in 3" :key="i" />
          </div>

          <TransitionGroup v-else name="list" tag="div" class="grid gap-3">
            <div
              v-for="model in modelsStore.models"
              :key="model.id"
              class="card card-hover p-4"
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
                      class="btn-secondary text-sm btn-press"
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
                      class="btn-primary text-sm btn-press"
                      @click="modelsStore.loadModel(model.id)"
                    >
                      Load
                    </button>
                  </template>
                </div>
              </div>
            </div>
          </TransitionGroup>

          <div v-if="modelsStore.models.length === 0 && !modelsStore.isLoading" class="text-center py-12 text-text-secondary animate-fadeIn">
            <svg class="w-16 h-16 mx-auto mb-4 text-text-secondary/30" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M20 7l-8-4-8 4m16 0l-8 4m8-4v10l-8 4m0-10L4 7m8 4v10M4 7v10l8 4" />
            </svg>
            <p>No models found</p>
            <p class="text-sm mt-1">Pull models from the Catalog tab or add GGUF files to ~/.clowd/models/</p>
          </div>
        </div>

        <!-- Catalog Tab -->
        <div v-else key="catalog">
          <!-- Chat Models -->
          <div class="mb-6">
            <h3 class="text-sm font-medium text-text-secondary mb-3">Chat Models</h3>
            <TransitionGroup name="list" tag="div" class="grid gap-3">
              <div
                v-for="model in modelsStore.chatModels"
                :key="model.ollamaName"
                class="card card-hover p-4"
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
                      <Tooltip :text="getTierTooltip(modelsStore.getCompatibilityTier(model.estimatedRamMb))">
                        <span
                          class="text-xs px-2 py-0.5 rounded cursor-help"
                          :class="getTierColor(modelsStore.getCompatibilityTier(model.estimatedRamMb))"
                        >
                          {{ getTierLabel(modelsStore.getCompatibilityTier(model.estimatedRamMb)) }}
                        </span>
                      </Tooltip>
                    </div>
                    <div class="text-xs text-text-secondary mt-1">
                      {{ model.description }}
                    </div>
                    <div class="text-xs text-text-secondary/60 mt-1">
                      ~{{ model.estimatedRamMb }} MB memory | {{ model.ollamaName }}
                    </div>
                  </div>
                  <button
                    class="btn-primary text-sm ml-4 btn-press"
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
            </TransitionGroup>
          </div>

          <!-- Embedding Models -->
          <div class="mb-6">
            <h3 class="text-sm font-medium text-text-secondary mb-3">Embedding Models</h3>
            <TransitionGroup name="list" tag="div" class="grid gap-3">
              <div
                v-for="model in modelsStore.embeddingModels"
                :key="model.ollamaName"
                class="card card-hover p-4"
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
                      ~{{ model.estimatedRamMb }} MB memory | {{ model.ollamaName }}
                    </div>
                  </div>
                  <button
                    class="btn-primary text-sm ml-4 btn-press"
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
            </TransitionGroup>
          </div>

          <!-- Vision Models -->
          <div v-if="modelsStore.visionModels.length > 0">
            <h3 class="text-sm font-medium text-text-secondary mb-3">Vision Models</h3>
            <TransitionGroup name="list" tag="div" class="grid gap-3">
              <div
                v-for="model in modelsStore.visionModels"
                :key="model.ollamaName"
                class="card card-hover p-4"
              >
                <div class="flex items-center justify-between">
                  <div class="flex-1 min-w-0">
                    <div class="flex items-center gap-2">
                      <span class="font-medium">{{ model.displayName }}</span>
                      <Tooltip :text="getTierTooltip(modelsStore.getCompatibilityTier(model.estimatedRamMb))">
                        <span
                          class="text-xs px-2 py-0.5 rounded cursor-help"
                          :class="getTierColor(modelsStore.getCompatibilityTier(model.estimatedRamMb))"
                        >
                          {{ getTierLabel(modelsStore.getCompatibilityTier(model.estimatedRamMb)) }}
                        </span>
                      </Tooltip>
                    </div>
                    <div class="text-xs text-text-secondary mt-1">
                      {{ model.description }}
                    </div>
                    <div class="text-xs text-text-secondary/60 mt-1">
                      ~{{ model.estimatedRamMb }} MB memory | {{ model.ollamaName }}
                    </div>
                  </div>
                  <button
                    class="btn-primary text-sm ml-4 btn-press"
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
            </TransitionGroup>
          </div>
        </div>
      </Transition>
    </div>
  </div>
</template>
