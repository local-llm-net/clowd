<script setup lang="ts">
import { onMounted } from 'vue'
import { useSettingsStore } from '@/stores/settings'
import type { SettingsTab } from '@/types'

const settingsStore = useSettingsStore()

const tabs: { id: SettingsTab; label: string }[] = [
  { id: 'inference', label: 'Inference' },
  { id: 'models', label: 'Models' },
  { id: 'storage', label: 'Storage' },
  { id: 'chunking', label: 'Chunking' },
  { id: 'retrieval', label: 'Retrieval' },
  { id: 'api', label: 'API' },
  { id: 'appearance', label: 'Appearance' },
]

onMounted(async () => {
  await settingsStore.loadSettings()
})
</script>

<template>
  <div class="h-full flex flex-col p-4">
    <!-- Header -->
    <div class="flex items-center justify-between mb-4">
      <h1 class="text-xl font-semibold">Settings</h1>
      <div v-if="settingsStore.hasUnsavedChanges" class="flex items-center gap-2">
        <button class="btn-ghost text-sm" @click="settingsStore.discardChanges">
          Discard
        </button>
        <button
          class="btn-primary text-sm"
          :disabled="settingsStore.isSaving"
          @click="settingsStore.saveSettings"
        >
          {{ settingsStore.isSaving ? 'Saving...' : 'Save Changes' }}
        </button>
      </div>
    </div>

    <!-- Tabs -->
    <div class="flex gap-1 mb-4 overflow-x-auto pb-1">
      <button
        v-for="tab in tabs"
        :key="tab.id"
        class="px-3 py-1.5 rounded-md text-sm whitespace-nowrap transition-colors"
        :class="settingsStore.currentTab === tab.id
          ? 'bg-accent text-white'
          : 'text-text-secondary hover:bg-bg-tertiary'"
        @click="settingsStore.setTab(tab.id)"
      >
        {{ tab.label }}
      </button>
    </div>

    <!-- Tab Content -->
    <div class="flex-1 overflow-y-auto">
      <!-- Inference Settings -->
      <div v-if="settingsStore.currentTab === 'inference'" class="space-y-4">
        <div class="card p-4 space-y-4">
          <div class="flex items-center justify-between">
            <div>
              <div class="font-medium">Prefer GPU</div>
              <div class="text-sm text-text-secondary">Use GPU acceleration when available</div>
            </div>
            <button
              class="w-12 h-6 rounded-full transition-colors relative"
              :class="settingsStore.data.inference.preferGpu ? 'bg-accent' : 'bg-bg-tertiary'"
              @click="settingsStore.updateInference('preferGpu', !settingsStore.data.inference.preferGpu)"
            >
              <span
                class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
                :class="settingsStore.data.inference.preferGpu ? 'left-7' : 'left-1'"
              ></span>
            </button>
          </div>

          <div class="flex items-center justify-between">
            <div>
              <div class="font-medium">Use Memory Mapping</div>
              <div class="text-sm text-text-secondary">Use mmap for faster model loading</div>
            </div>
            <button
              class="w-12 h-6 rounded-full transition-colors relative"
              :class="settingsStore.data.inference.useMmap ? 'bg-accent' : 'bg-bg-tertiary'"
              @click="settingsStore.updateInference('useMmap', !settingsStore.data.inference.useMmap)"
            >
              <span
                class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
                :class="settingsStore.data.inference.useMmap ? 'left-7' : 'left-1'"
              ></span>
            </button>
          </div>

          <div>
            <div class="flex items-center justify-between mb-2">
              <span class="font-medium">Threads</span>
              <span class="text-sm text-text-secondary">{{ settingsStore.data.inference.nThreads }}</span>
            </div>
            <input
              type="range"
              :value="settingsStore.data.inference.nThreads"
              min="1"
              max="32"
              class="w-full"
              @input="settingsStore.updateInference('nThreads', Number(($event.target as HTMLInputElement).value))"
            />
          </div>

          <div>
            <div class="flex items-center justify-between mb-2">
              <span class="font-medium">Context Size</span>
              <span class="text-sm text-text-secondary">{{ settingsStore.data.inference.defaultContextSize }}</span>
            </div>
            <input
              type="range"
              :value="settingsStore.data.inference.defaultContextSize"
              min="512"
              max="32768"
              step="512"
              class="w-full"
              @input="settingsStore.updateInference('defaultContextSize', Number(($event.target as HTMLInputElement).value))"
            />
          </div>

          <div>
            <div class="flex items-center justify-between mb-2">
              <span class="font-medium">Temperature</span>
              <span class="text-sm text-text-secondary">{{ settingsStore.data.inference.temperature.toFixed(2) }}</span>
            </div>
            <input
              type="range"
              :value="settingsStore.data.inference.temperature * 100"
              min="0"
              max="200"
              class="w-full"
              @input="settingsStore.updateInference('temperature', Number(($event.target as HTMLInputElement).value) / 100)"
            />
          </div>
        </div>
      </div>

      <!-- Models Settings -->
      <div v-else-if="settingsStore.currentTab === 'models'" class="space-y-4">
        <div class="card p-4 space-y-4">
          <div>
            <label class="font-medium block mb-2">Embedding Model</label>
            <input
              :value="settingsStore.data.models.embeddingModelId"
              type="text"
              class="input w-full"
              @input="settingsStore.updateModels('embeddingModelId', ($event.target as HTMLInputElement).value)"
            />
          </div>

          <div class="flex items-center justify-between">
            <div>
              <div class="font-medium">Auto-download Embedding Model</div>
              <div class="text-sm text-text-secondary">Automatically download if not present</div>
            </div>
            <button
              class="w-12 h-6 rounded-full transition-colors relative"
              :class="settingsStore.data.models.autoDownloadEmbedding ? 'bg-accent' : 'bg-bg-tertiary'"
              @click="settingsStore.updateModels('autoDownloadEmbedding', !settingsStore.data.models.autoDownloadEmbedding)"
            >
              <span
                class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
                :class="settingsStore.data.models.autoDownloadEmbedding ? 'left-7' : 'left-1'"
              ></span>
            </button>
          </div>
        </div>
      </div>

      <!-- Storage Settings -->
      <div v-else-if="settingsStore.currentTab === 'storage'" class="space-y-4">
        <div class="card p-4 space-y-4">
          <div>
            <label class="font-medium block mb-2">Data Directory</label>
            <input
              :value="settingsStore.data.storage.dataDirectory"
              type="text"
              class="input w-full"
              disabled
            />
          </div>
          <div>
            <label class="font-medium block mb-2">Models Directory</label>
            <input
              :value="settingsStore.data.storage.modelsDirectory"
              type="text"
              class="input w-full"
              disabled
            />
          </div>
        </div>
      </div>

      <!-- Chunking Settings -->
      <div v-else-if="settingsStore.currentTab === 'chunking'" class="space-y-4">
        <div class="card p-4 space-y-4">
          <div>
            <div class="flex items-center justify-between mb-2">
              <span class="font-medium">Chunk Size</span>
              <span class="text-sm text-text-secondary">{{ settingsStore.data.chunking.chunkSize }}</span>
            </div>
            <input
              type="range"
              :value="settingsStore.data.chunking.chunkSize"
              min="128"
              max="2048"
              step="64"
              class="w-full"
              @input="settingsStore.updateChunking('chunkSize', Number(($event.target as HTMLInputElement).value))"
            />
          </div>

          <div>
            <div class="flex items-center justify-between mb-2">
              <span class="font-medium">Chunk Overlap</span>
              <span class="text-sm text-text-secondary">{{ settingsStore.data.chunking.chunkOverlap }}</span>
            </div>
            <input
              type="range"
              :value="settingsStore.data.chunking.chunkOverlap"
              min="0"
              max="256"
              step="16"
              class="w-full"
              @input="settingsStore.updateChunking('chunkOverlap', Number(($event.target as HTMLInputElement).value))"
            />
          </div>
        </div>
      </div>

      <!-- Retrieval Settings -->
      <div v-else-if="settingsStore.currentTab === 'retrieval'" class="space-y-4">
        <div class="card p-4 space-y-4">
          <div>
            <div class="flex items-center justify-between mb-2">
              <span class="font-medium">Keyword Weight</span>
              <span class="text-sm text-text-secondary">{{ settingsStore.data.retrieval.keywordWeight.toFixed(2) }}</span>
            </div>
            <input
              type="range"
              :value="settingsStore.data.retrieval.keywordWeight * 100"
              min="0"
              max="100"
              class="w-full"
              @input="settingsStore.updateRetrieval('keywordWeight', Number(($event.target as HTMLInputElement).value) / 100)"
            />
          </div>

          <div>
            <div class="flex items-center justify-between mb-2">
              <span class="font-medium">Semantic Weight</span>
              <span class="text-sm text-text-secondary">{{ settingsStore.data.retrieval.semanticWeight.toFixed(2) }}</span>
            </div>
            <input
              type="range"
              :value="settingsStore.data.retrieval.semanticWeight * 100"
              min="0"
              max="100"
              class="w-full"
              @input="settingsStore.updateRetrieval('semanticWeight', Number(($event.target as HTMLInputElement).value) / 100)"
            />
          </div>

          <div>
            <div class="flex items-center justify-between mb-2">
              <span class="font-medium">Top K Results</span>
              <span class="text-sm text-text-secondary">{{ settingsStore.data.retrieval.retrievalTopK }}</span>
            </div>
            <input
              type="range"
              :value="settingsStore.data.retrieval.retrievalTopK"
              min="1"
              max="20"
              class="w-full"
              @input="settingsStore.updateRetrieval('retrievalTopK', Number(($event.target as HTMLInputElement).value))"
            />
          </div>
        </div>
      </div>

      <!-- API Settings -->
      <div v-else-if="settingsStore.currentTab === 'api'" class="space-y-4">
        <div class="card p-4 space-y-4">
          <div class="flex items-center justify-between">
            <div>
              <div class="font-medium">Enable API</div>
              <div class="text-sm text-text-secondary">Start HTTP API server</div>
            </div>
            <button
              class="w-12 h-6 rounded-full transition-colors relative"
              :class="settingsStore.data.api.apiEnabled ? 'bg-accent' : 'bg-bg-tertiary'"
              @click="settingsStore.updateApi('apiEnabled', !settingsStore.data.api.apiEnabled)"
            >
              <span
                class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
                :class="settingsStore.data.api.apiEnabled ? 'left-7' : 'left-1'"
              ></span>
            </button>
          </div>

          <div>
            <label class="font-medium block mb-2">Host</label>
            <input
              :value="settingsStore.data.api.apiHost"
              type="text"
              class="input w-full"
              @input="settingsStore.updateApi('apiHost', ($event.target as HTMLInputElement).value)"
            />
          </div>

          <div>
            <label class="font-medium block mb-2">Port</label>
            <input
              :value="settingsStore.data.api.apiPort"
              type="number"
              class="input w-full"
              @input="settingsStore.updateApi('apiPort', Number(($event.target as HTMLInputElement).value))"
            />
          </div>
        </div>
      </div>

      <!-- Appearance Settings -->
      <div v-else-if="settingsStore.currentTab === 'appearance'" class="space-y-4">
        <div class="card p-4 space-y-4">
          <div>
            <label class="font-medium block mb-2">Theme</label>
            <select
              :value="settingsStore.data.appearance.theme"
              class="input w-full"
              @change="settingsStore.updateAppearance('theme', ($event.target as HTMLSelectElement).value as 'dark' | 'light' | 'system')"
            >
              <option value="dark">Dark</option>
              <option value="light">Light (Coming Soon)</option>
              <option value="system">System (Coming Soon)</option>
            </select>
          </div>

          <div>
            <div class="flex items-center justify-between mb-2">
              <span class="font-medium">Font Size</span>
              <span class="text-sm text-text-secondary">{{ settingsStore.data.appearance.fontSize }}px</span>
            </div>
            <input
              type="range"
              :value="settingsStore.data.appearance.fontSize"
              min="12"
              max="20"
              class="w-full"
              @input="settingsStore.updateAppearance('fontSize', Number(($event.target as HTMLInputElement).value))"
            />
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
