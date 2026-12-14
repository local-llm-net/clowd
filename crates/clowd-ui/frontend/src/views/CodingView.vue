<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useCodingStore } from '@/stores/coding'
import { useModelsStore } from '@/stores/models'
import Tooltip from '@/components/ui/Tooltip.vue'
import { useCompatibilityTier } from '@/composables/useCompatibilityTier'

const codingStore = useCodingStore()
const modelsStore = useModelsStore()

const { getTierColor, getTierLabel, getTierTooltip } = useCompatibilityTier()

const activeTab = ref<'models' | 'api'>('models')
const copiedEndpoint = ref<string | null>(null)

// Health-probe state: pulse `/health` every 5s while the API tab is open and
// the server is reported running. Null = no probe in flight yet.
const healthOk = ref<boolean | null>(null)
let healthHandle: ReturnType<typeof setInterval> | null = null

async function probeHealth() {
  const endpoint = codingStore.openaiEndpoint
  if (!codingStore.isServerRunning || !endpoint) {
    healthOk.value = null
    return
  }
  // openaiEndpoint ends in /v1; trim to get the root for /health.
  const root = endpoint.replace(/\/v1\/?$/, '')
  try {
    const r = await fetch(`${root}/health`)
    healthOk.value = r.ok
  } catch {
    healthOk.value = false
  }
}

function startHealthPolling() {
  stopHealthPolling()
  void probeHealth()
  healthHandle = setInterval(() => void probeHealth(), 5000)
}
function stopHealthPolling() {
  if (healthHandle) {
    clearInterval(healthHandle)
    healthHandle = null
  }
}

watch(
  () => [activeTab.value, codingStore.isServerRunning] as const,
  ([tab, running]) => {
    if (tab === 'api' && running) startHealthPolling()
    else stopHealthPolling()
  },
  { immediate: true }
)

onMounted(async () => {
  await codingStore.initialize()
})
onBeforeUnmount(stopHealthPolling)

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
        class="px-3 py-1.5 text-sm rounded-lg transition-colors btn-press"
        :class="activeTab === 'models' ? 'bg-accent text-white' : 'bg-bg-tertiary text-text-secondary hover:text-text-primary'"
        @click="activeTab = 'models'"
      >
        Coding Models
      </button>
      <button
        class="px-3 py-1.5 text-sm rounded-lg transition-colors btn-press"
        :class="activeTab === 'api' ? 'bg-accent text-white' : 'bg-bg-tertiary text-text-secondary hover:text-text-primary'"
        @click="activeTab = 'api'"
      >
        API Server
      </button>
    </div>

    <!-- Content -->
    <div class="flex-1 overflow-y-auto">
      <Transition name="slide-fade" mode="out-in">
        <!-- Coding Models Tab -->
        <div v-if="activeTab === 'models'" key="models">
          <div class="mb-4">
            <p class="text-sm text-text-secondary">
              Curated coding models optimized for code completion, generation, and assistance.
              These models can be used with external tools via the API Server.
            </p>
          </div>

          <TransitionGroup name="list" tag="div" class="grid gap-3">
            <div
              v-for="model in codingStore.codingModels"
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
                      Recommended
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

          <div v-if="codingStore.codingModels.length === 0" class="text-center py-12 text-text-secondary">
            <svg class="w-16 h-16 mx-auto mb-4 text-text-secondary/30" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4" />
            </svg>
            <p>Loading coding models...</p>
          </div>
        </div>

        <!-- API Server Tab -->
        <div v-else key="api">
          <!-- Server Control -->
          <div class="card p-4 mb-4">
            <div class="flex items-center justify-between mb-4">
              <div>
                <h2 class="font-medium flex items-center gap-2">
                  API Server
                  <span
                    v-if="codingStore.isServerRunning"
                    class="inline-flex items-center gap-1 text-xs"
                    :class="healthOk === true ? 'text-success' : healthOk === false ? 'text-error' : 'text-text-secondary'"
                  >
                    <span
                      class="w-1.5 h-1.5 rounded-full"
                      :class="healthOk === true ? 'bg-success' : healthOk === false ? 'bg-error' : 'bg-text-secondary animate-pulse'"
                    ></span>
                    {{ healthOk === true ? 'healthy' : healthOk === false ? 'unreachable' : 'probing' }}
                  </span>
                </h2>
                <p class="text-xs text-text-secondary mt-1">
                  OpenAI & Anthropic compatible endpoint for external tools
                </p>
              </div>
              <button
                v-if="!codingStore.isServerRunning"
                class="btn-primary btn-press"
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
                class="btn-secondary btn-press"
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
                  class="btn-secondary text-xs px-2 py-1 btn-press"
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
                  class="btn-secondary text-xs px-2 py-1 btn-press"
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
                  class="absolute top-2 right-2 btn-secondary text-xs px-2 py-1 btn-press"
                  @click="copyToClipboard(codingStore.connectionInstructions.curlExample, 'curl')"
                >
                  {{ copiedEndpoint === 'curl' ? 'Copied!' : 'Copy' }}
                </button>
              </div>
            </div>
          </div>

          <!-- Server Not Running State -->
          <div v-if="!codingStore.isServerRunning" class="text-center py-12 text-text-secondary animate-fadeIn">
            <div class="w-16 h-16 mx-auto mb-4 rounded-2xl bg-accent/10 flex items-center justify-center">
              <svg class="w-8 h-8 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M5 12h14M5 12a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v4a2 2 0 01-2 2M5 12a2 2 0 00-2 2v4a2 2 0 002 2h14a2 2 0 002-2v-4a2 2 0 00-2-2m-2-4h.01M17 16h.01" />
              </svg>
            </div>
            <h2 class="text-lg font-semibold text-text-primary mb-1">Connect Your Code Editor</h2>
            <p class="text-sm mb-4">Start the API server to use Clowd with Cursor, VS Code, and other tools</p>
            <button
              class="btn-primary btn-press text-sm"
              :disabled="codingStore.isStartingServer"
              @click="codingStore.startApiServer()"
            >
              Start Server
            </button>
          </div>
        </div>
      </Transition>
    </div>
  </div>
</template>
