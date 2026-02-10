<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useCodingStore } from '@/stores/coding'
import { useModelsStore } from '@/stores/models'
import type { CompatibilityTier } from '@/types'

const codingStore = useCodingStore()
const modelsStore = useModelsStore()

const activeTab = ref<'models' | 'api'>('models')
const copiedEndpoint = ref<string | null>(null)

onMounted(async () => {
  await codingStore.initialize()
})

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

async function copyToClipboard(text: string, label: string) {
  try {
    await navigator.clipboard.writeText(text)
    copiedEndpoint.value = label
    setTimeout(() => {
      copiedEndpoint.value = null
    }, 2000)
  } catch (error) {
    console.error('Failed to copy:', error)
  }
}
</script>

<template>
  <div class="h-full flex flex-col p-4">
    <!-- Header -->
    <div class="flex items-center justify-between mb-4">
      <h1 class="text-xl font-semibold">Coding Assistant</h1>
      <div class="flex items-center gap-2">
        <span
          class="flex items-center gap-1.5 text-sm px-3 py-1 rounded-full"
          :class="codingStore.isServerRunning ? 'bg-success/20 text-success' : 'bg-bg-tertiary text-text-secondary'"
        >
          <span class="w-2 h-2 rounded-full" :class="codingStore.isServerRunning ? 'bg-success' : 'bg-text-secondary'"></span>
          {{ codingStore.isServerRunning ? 'API Running' : 'API Stopped' }}
        </span>
      </div>
    </div>

    <!-- Tabs -->
    <div class="flex gap-2 mb-4">
      <button
        class="px-3 py-1.5 text-sm rounded-lg transition-colors"
        :class="activeTab === 'models' ? 'bg-accent text-white' : 'bg-bg-tertiary text-text-secondary hover:text-text-primary'"
        @click="activeTab = 'models'"
      >
        Coding Models
      </button>
      <button
        class="px-3 py-1.5 text-sm rounded-lg transition-colors"
        :class="activeTab === 'api' ? 'bg-accent text-white' : 'bg-bg-tertiary text-text-secondary hover:text-text-primary'"
        @click="activeTab = 'api'"
      >
        API Server
      </button>
    </div>

    <!-- Content -->
    <div class="flex-1 overflow-y-auto">
      <!-- Coding Models Tab -->
      <template v-if="activeTab === 'models'">
        <div class="mb-4">
          <p class="text-sm text-text-secondary">
            Curated coding models optimized for code completion, generation, and assistance.
            These models can be used with external tools via the API Server.
          </p>
        </div>

        <div class="grid gap-3">
          <div
            v-for="model in codingStore.codingModels"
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

          <div v-if="codingStore.codingModels.length === 0" class="text-center py-12 text-text-secondary">
            <svg class="w-16 h-16 mx-auto mb-4 text-text-secondary/30" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4" />
            </svg>
            <p>Loading coding models...</p>
          </div>
        </div>
      </template>

      <!-- API Server Tab -->
      <template v-else>
        <!-- Server Control -->
        <div class="card p-4 mb-4">
          <div class="flex items-center justify-between mb-4">
            <div>
              <h2 class="font-medium">API Server</h2>
              <p class="text-xs text-text-secondary mt-1">
                OpenAI & Anthropic compatible endpoint for external tools
              </p>
            </div>
            <button
              v-if="!codingStore.isServerRunning"
              class="btn-primary"
              :disabled="codingStore.isStartingServer"
              @click="codingStore.startApiServer()"
            >
              <template v-if="codingStore.isStartingServer">
                <div class="w-4 h-4 border-2 border-white border-t-transparent rounded-full animate-spin mr-2"></div>
                Starting...
              </template>
              <template v-else>Start Server</template>
            </button>
            <button
              v-else
              class="btn-secondary"
              :disabled="codingStore.isStoppingServer"
              @click="codingStore.stopApiServer()"
            >
              <template v-if="codingStore.isStoppingServer">
                <div class="w-4 h-4 border-2 border-text-primary border-t-transparent rounded-full animate-spin mr-2"></div>
                Stopping...
              </template>
              <template v-else>Stop Server</template>
            </button>
          </div>

          <!-- Endpoints -->
          <div v-if="codingStore.isServerRunning && codingStore.apiServerStatus" class="space-y-3">
            <div class="flex items-center justify-between p-3 rounded-lg bg-bg-tertiary">
              <div>
                <div class="text-xs text-text-secondary">OpenAI Endpoint</div>
                <div class="font-mono text-sm">{{ codingStore.openaiEndpoint }}</div>
              </div>
              <button
                class="btn-secondary text-xs px-2 py-1"
                @click="copyToClipboard(codingStore.openaiEndpoint || '', 'openai')"
              >
                {{ copiedEndpoint === 'openai' ? 'Copied!' : 'Copy' }}
              </button>
            </div>

            <div class="flex items-center justify-between p-3 rounded-lg bg-bg-tertiary">
              <div>
                <div class="text-xs text-text-secondary">Anthropic Endpoint</div>
                <div class="font-mono text-sm">{{ codingStore.anthropicEndpoint }}</div>
              </div>
              <button
                class="btn-secondary text-xs px-2 py-1"
                @click="copyToClipboard(codingStore.anthropicEndpoint || '', 'anthropic')"
              >
                {{ copiedEndpoint === 'anthropic' ? 'Copied!' : 'Copy' }}
              </button>
            </div>
          </div>
        </div>

        <!-- Connection Instructions -->
        <div v-if="codingStore.isServerRunning && codingStore.connectionInstructions" class="card p-4">
          <h2 class="font-medium mb-4">Connect Your Tools</h2>

          <!-- Cursor IDE -->
          <div class="mb-6">
            <h3 class="text-sm font-medium text-text-secondary mb-2">Cursor IDE</h3>
            <div class="bg-bg-tertiary p-3 rounded-lg font-mono text-xs space-y-1">
              <div><span class="text-text-secondary">Base URL:</span> {{ codingStore.connectionInstructions.cursor.baseUrl }}</div>
              <div><span class="text-text-secondary">API Key:</span> {{ codingStore.connectionInstructions.cursor.apiKey }}</div>
              <div><span class="text-text-secondary">Model:</span> {{ codingStore.connectionInstructions.cursor.model }}</div>
            </div>
            <p class="text-xs text-text-secondary mt-2">
              Settings > Models > OpenAI API Base
            </p>
          </div>

          <!-- Continue.dev -->
          <div class="mb-6">
            <h3 class="text-sm font-medium text-text-secondary mb-2">Continue.dev</h3>
            <div class="bg-bg-tertiary p-3 rounded-lg">
              <pre class="font-mono text-xs overflow-x-auto whitespace-pre-wrap">{{ codingStore.connectionInstructions.continueDev.configSnippet }}</pre>
            </div>
            <p class="text-xs text-text-secondary mt-2">
              Add to ~/.continue/config.json
            </p>
          </div>

          <!-- VS Code -->
          <div class="mb-6">
            <h3 class="text-sm font-medium text-text-secondary mb-2">VS Code</h3>
            <div class="bg-bg-tertiary p-3 rounded-lg">
              <pre class="font-mono text-xs overflow-x-auto whitespace-pre-wrap">{{ codingStore.connectionInstructions.vscode.settings }}</pre>
            </div>
            <p class="text-xs text-text-secondary mt-2">
              Add to VS Code settings.json
            </p>
          </div>

          <!-- cURL Example -->
          <div>
            <h3 class="text-sm font-medium text-text-secondary mb-2">cURL Test</h3>
            <div class="bg-bg-tertiary p-3 rounded-lg relative">
              <pre class="font-mono text-xs overflow-x-auto whitespace-pre-wrap">{{ codingStore.connectionInstructions.curlExample }}</pre>
              <button
                class="absolute top-2 right-2 btn-secondary text-xs px-2 py-1"
                @click="copyToClipboard(codingStore.connectionInstructions.curlExample, 'curl')"
              >
                {{ copiedEndpoint === 'curl' ? 'Copied!' : 'Copy' }}
              </button>
            </div>
          </div>
        </div>

        <!-- Server Not Running State -->
        <div v-if="!codingStore.isServerRunning" class="text-center py-12 text-text-secondary">
          <svg class="w-16 h-16 mx-auto mb-4 text-text-secondary/30" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M5 12h14M5 12a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v4a2 2 0 01-2 2M5 12a2 2 0 00-2 2v4a2 2 0 002 2h14a2 2 0 002-2v-4a2 2 0 00-2-2m-2-4h.01M17 16h.01" />
          </svg>
          <p>Start the API server to connect external tools</p>
          <p class="text-sm mt-1">Exposes OpenAI & Anthropic compatible endpoints</p>
        </div>
      </template>
    </div>
  </div>
</template>
