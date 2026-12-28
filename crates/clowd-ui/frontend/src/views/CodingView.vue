<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useSettingsStore } from '@/stores/settings'
import { useToastStore } from '@/stores/toast'
import { isWindows } from '@/services/windows'
import { toolExamples } from '@/services/localTools'
import acpSource from '@/agents/clowd-acp.mjs?raw'
import { useCodingStore } from '@/stores/coding'
import { useModelsStore } from '@/stores/models'
import Tooltip from '@/components/ui/Tooltip.vue'
import { useCompatibilityTier } from '@/composables/useCompatibilityTier'

const codingStore = useCodingStore()
const modelsStore = useModelsStore()

const { getTierColor, getTierLabel, getTierTooltip } = useCompatibilityTier()

const route = useRoute()
const router = useRouter()
const settings = useSettingsStore()
const activeTab = ref<'models' | 'api'>(isWindows && route.query.tab === 'api' ? 'api' : 'models')
watch(() => route.query.tab, tab => {
  if (isWindows) activeTab.value = tab === 'api' ? 'api' : 'models'
})
function selectTab(tab: 'models' | 'api') {
  if (isWindows) void router.replace({ query: { ...route.query, tab } })
  else activeTab.value = tab
}
const examples = computed(() => {
  const { defaultContextSize, maxTokens } = settings.savedInference
  return toolExamples(codingStore.openaiEndpoint ?? '', !!codingStore.apiServerConfig?.apiKey,
    defaultContextSize, maxTokens)
})
const selected = ref<keyof ReturnType<typeof toolExamples>>('OpenCode')
const chatReady = ref(false)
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
    const r = await fetch(`${root}/health`, isWindows
      ? { redirect: 'error', signal: AbortSignal.timeout(4000) } : undefined)
    if (isWindows) {
      const body = await r.json()
      healthOk.value = r.ok && body.kind === 'clowd' && body.status === 'ok'
      chatReady.value = healthOk.value && body.model_loaded === true
    } else healthOk.value = r.ok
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
  healthOk.value = null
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
    useToastStore().error('Clipboard unavailable. Select the text and copy it manually.')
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
        @click="selectTab('models')"
      >
        Coding Models
      </button>
      <button
        class="px-3 py-1.5 text-sm rounded-lg transition-colors btn-press"
        :class="activeTab === 'api' ? 'bg-accent text-white' : 'bg-bg-tertiary text-text-secondary hover:text-text-primary'"
        @click="selectTab('api')"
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
                  <template v-if="isWindows">
                    Starting the server also enables it on the next launch. Stop it here to disable it.
                    <span v-if="codingStore.apiServerStatus" class="block selectable">
                      Host: {{ codingStore.apiServerStatus.host }} · Port: {{ codingStore.apiServerStatus.port }}
                    </span>
                  </template>
                  <template v-else>OpenAI & Anthropic compatible endpoint for external tools</template>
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

          <section v-if="isWindows && codingStore.isServerRunning && codingStore.openaiEndpoint && codingStore.apiServerConfig"
            class="card p-4 space-y-3 text-sm" aria-labelledby="connect-tools">
            <div class="flex items-center justify-between gap-3">
              <h2 id="connect-tools" class="font-medium">Connect tools</h2>
              <button class="btn-secondary text-xs" @click="probeHealth">Check server</button>
            </div>
            <p role="status">
              <template v-if="healthOk === null">Checking Clowd…</template>
              <template v-else-if="!healthOk">Cannot reach Clowd. Check the API host and port.</template>
              <template v-else-if="!chatReady">
                Server running. <router-link to="/models" class="text-accent underline">Load a chat model</router-link> to accept requests.
              </template>
              <template v-else>Ready for text chat. The model ID <code>clowd</code> follows the model loaded in Clowd.</template>
            </p>
            <div class="flex flex-wrap gap-2">
              <button v-for="(_, tool) in examples" :key="tool" :aria-pressed="selected === tool"
                class="px-3 py-1.5 rounded-lg" :class="selected === tool ? 'bg-accent text-white' : 'bg-bg-tertiary'"
                @click="selected = tool">{{ tool }}</button>
            </div>
            <p v-if="selected === 'OpenCode'" class="selectable">
              Merge the <code>providers.clowd</code> entry into your project’s <code>opencode.jsonc</code>.
              Save, then select <code>clowd/clowd</code> in <code>/models</code>. Tool calling is disabled.
            </p>
            <div v-else-if="selected === 'ACP'" class="selectable space-y-2">
              <p>Save the adapter as <code>clowd-acp.mjs</code> in a trusted folder. Install Node.js 22+
                and replace the example path below with its full path in Zed settings.</p>
              <p>Agent Client Protocol supports streaming chat on 127.0.0.1 or [::1].
                Paste file contents directly. Links are references only; tools are disabled.</p>
              <button class="btn-secondary text-xs" @click="copyToClipboard(acpSource, 'adapter')">
                {{ copiedEndpoint === 'adapter' ? 'Copied!' : 'Copy adapter source' }}
              </button>
            </div>
            <p v-else-if="selected === 'Continue (VS Code)'" class="selectable">
              Add the Clowd entry to the models list in <code>~/.continue/config.yaml</code>.
            </p>
            <p v-else-if="selected === 'PowerShell'">Run this in PowerShell to send a short test message.</p>
            <p v-else>Use these values in a local client that supports OpenAI Chat Completions, such as an editor extension.</p>
            <p v-if="codingStore.apiServerConfig.apiKey" class="text-text-secondary selectable">
              Authentication is enabled. Use the token from Settings → API.
              <template v-if="selected === 'Continue (VS Code)'">Define <code>CLOWD_API_KEY</code> in Continue’s local secrets.</template>
              <template v-else-if="selected !== 'OpenAI-compatible'">Set <code>CLOWD_API_KEY</code> in the client’s environment.</template>
              The token is excluded from copied text.
            </p>
            <div class="bg-bg-tertiary p-3 rounded-lg space-y-2">
              <button class="btn-secondary text-xs" @click="copyToClipboard(examples[selected], selected)">
                {{ copiedEndpoint === selected ? 'Copied!' : `Copy ${selected} setup` }}
              </button>
              <pre class="selectable text-xs font-mono overflow-auto max-h-64">{{ examples[selected] }}</pre>
            </div>
          </section>
          <div v-if="!isWindows && codingStore.isServerRunning && codingStore.connectionInstructions" class="card p-4">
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
          <div v-if="isWindows && !codingStore.isServerRunning" class="card p-4 space-y-2 text-sm">
            <h2 class="font-medium">Connect tools</h2>
            <p>Start the server above for ACP, OpenCode, Continue, PowerShell and OpenAI-compatible clients.</p>
            <p class="text-text-secondary">For apps on this PC, use 127.0.0.1 in Settings → API. Local apps can send requests without a token unless you set one.</p>
          </div>
          <div v-else-if="!codingStore.isServerRunning" class="text-center py-12 text-text-secondary animate-fadeIn">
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
