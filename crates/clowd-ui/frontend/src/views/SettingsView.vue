<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useSettingsStore } from '@/stores/settings'
import { useSystemStore } from '@/stores/system'
import { useToolsStore } from '@/stores/tools'
import { useToastStore } from '@/stores/toast'
import type { McpServerEntry, SettingsTab } from '@/types'
import HelpIcon from '@/components/ui/HelpIcon.vue'
import RemoteAccessPanel from '@/components/settings/RemoteAccessPanel.vue'
import PluginDirectory from '@/components/settings/PluginDirectory.vue'
import { isWindows, type WindowsDesktop } from '@/services/windows'

const settingsStore = useSettingsStore()
const systemStore = useSystemStore()
const toolsStore = useToolsStore()
const toastStore = useToastStore()
const desktop = ref<WindowsDesktop | null>(null)
const changingStartup = ref(false)
const checkingUpdate = ref(false)
const release = ref<{ version: string; newer: boolean } | null>(null)

async function checkForUpdate() {
  checkingUpdate.value = true
  release.value = null
  try {
    release.value = await invoke('windows_check_update')
  } catch (error) {
    toastStore.error(String(error))
  } finally {
    checkingUpdate.value = false
  }
}

async function openReleases() {
  try {
    await invoke('windows_open_releases')
  } catch (error) {
    toastStore.error(String(error))
  }
}

async function toggleStartup() {
  if (!desktop.value || desktop.value.startup === null || changingStartup.value) return
  changingStartup.value = true
  const enabled = !desktop.value.startup
  try {
    await invoke('windows_startup', { enabled })
    desktop.value.startup = enabled
  } catch (error) {
    toastStore.error(`Could not change Windows startup: ${error}`)
  } finally {
    changingStartup.value = false
  }
}

const tabs: { id: SettingsTab; label: string; badge?: string }[] = [
  { id: 'inference', label: 'Performance' },
  { id: 'models', label: 'Models' },
  { id: 'storage', label: 'Storage' },
  { id: 'chunking', label: 'Document Processing' },
  { id: 'retrieval', label: 'Search' },
  { id: 'api', label: 'API' },
  { id: 'remote', label: 'Remote access', badge: 'beta' },
  { id: 'tools', label: 'Tools' },
  { id: 'privacy', label: 'Privacy' },
  { id: 'appearance', label: 'Appearance' },
]

// MCP server entry being edited (null = no modal open)
const editingServer = ref<McpServerEntry | null>(null)
const editingIndex = ref<number | null>(null)
const newArg = ref('')
const newEnvKey = ref('')
const newEnvValue = ref('')
const newCorsOrigin = ref('')
const apiHealthOk = ref<boolean | null>(null)
let healthPollHandle: ReturnType<typeof setInterval> | null = null

// Voice input (Whisper) model
const whisperReady = ref(false)
const whisperDownloading = ref(false)
const whisperProgress = ref(0)

async function downloadWhisper() {
  whisperDownloading.value = true
  whisperProgress.value = 0
  const stop = await listen<{ modelId: string; percentage: number }>('model:download', (e) => {
    if (e.payload.modelId === 'whisper') whisperProgress.value = e.payload.percentage
  })
  try {
    await invoke<string>('download_whisper_model')
    whisperReady.value = true
    toastStore.success('Voice model ready: hold the mic button in Chat to dictate')
  } catch (e) {
    toastStore.error(`Download failed: ${e}`)
  } finally {
    stop()
    whisperDownloading.value = false
  }
}

onMounted(async () => {
  if (isWindows) {
    void invoke<WindowsDesktop>('windows_desktop').then(info => {
      desktop.value = info
    }).catch(() => toastStore.error('Could not read Windows desktop settings'))
  }
  await settingsStore.loadSettings()
  await toolsStore.refresh()
  whisperReady.value = await invoke<boolean>('has_whisper_model').catch(() => false)
})

function openServerModal(server?: McpServerEntry, index?: number) {
  editingServer.value = server
    ? { ...server, args: [...server.args], env: { ...server.env } }
    : { name: '', command: '', args: [], env: {}, enabled: true }
  editingIndex.value = index ?? null
}

function closeServerModal() {
  editingServer.value = null
  editingIndex.value = null
  newArg.value = ''
  newEnvKey.value = ''
  newEnvValue.value = ''
}

function saveServer() {
  if (!editingServer.value || !editingServer.value.name || !editingServer.value.command) {
    toastStore.error('Name and command are required')
    return
  }
  const list = [...settingsStore.data.tools.mcpServers]
  if (isWindows && list.some((s, i) => i !== editingIndex.value && s.name === editingServer.value?.name)) {
    toastStore.error('Choose a unique name for this MCP server.')
    return
  }
  if (editingIndex.value !== null) {
    list[editingIndex.value] = editingServer.value
  } else {
    list.push(editingServer.value)
  }
  settingsStore.updateTools('mcpServers', list)
  closeServerModal()
}

function removeServer(index: number) {
  const list = [...settingsStore.data.tools.mcpServers]
  list.splice(index, 1)
  settingsStore.updateTools('mcpServers', list)
}

async function testServer(server: McpServerEntry) {
  try {
    const tools = await toolsStore.testMcpServer({
      name: server.name,
      command: server.command,
      args: server.args,
      env: server.env,
    })
    toastStore.success(
      tools.length
        ? `OK — ${tools.length} tool(s): ${tools.map((t) => t.name).join(', ')}`
        : 'Server responded but advertised no tools'
    )
  } catch (e) {
    toastStore.error(`Test failed: ${e}`)
  }
}

function addArg() {
  if (editingServer.value && newArg.value.trim()) {
    editingServer.value.args.push(newArg.value.trim())
    newArg.value = ''
  }
}

function removeArg(i: number) {
  editingServer.value?.args.splice(i, 1)
}

function addEnvVar() {
  if (editingServer.value && newEnvKey.value && newEnvValue.value) {
    editingServer.value.env[newEnvKey.value] = newEnvValue.value
    newEnvKey.value = ''
    newEnvValue.value = ''
  }
}

function removeEnvVar(key: string) {
  if (editingServer.value) delete editingServer.value.env[key]
}

function addCorsOrigin() {
  const trimmed = newCorsOrigin.value.trim()
  if (!trimmed) return
  const list = [...settingsStore.data.api.corsOrigins, trimmed]
  settingsStore.updateApi('corsOrigins', list)
  newCorsOrigin.value = ''
}

function removeCorsOrigin(i: number) {
  const list = [...settingsStore.data.api.corsOrigins]
  list.splice(i, 1)
  settingsStore.updateApi('corsOrigins', list)
}

async function regenerateAuthToken() {
  // 32 random bytes from the OS CSPRNG, base64url (saved with the form).
  const token = await invoke<string>('generate_api_token')
  settingsStore.updateApi('authToken', token)
  toastStore.success('New token generated: save to apply')
}

async function copyAuthToken() {
  await navigator.clipboard.writeText(settingsStore.data.api.authToken)
  toastStore.success('Token copied')
}

async function reloadTools() {
  try {
    await toolsStore.reload()
    toastStore.success('Tools reloaded')
  } catch (e) {
    toastStore.error(`Reload failed: ${e}`)
  }
}

async function pollHealth() {
  if (!settingsStore.data.api.apiEnabled) {
    apiHealthOk.value = null
    return
  }
  const url = `http://${settingsStore.data.api.apiHost}:${settingsStore.data.api.apiPort}/health`
  try {
    const r = await fetch(url)
    apiHealthOk.value = r.ok
  } catch {
    apiHealthOk.value = false
  }
}

// Start a 5s poll when the API tab opens; clean up on leave.
function startHealthPoll() {
  if (healthPollHandle) return
  void pollHealth()
  healthPollHandle = setInterval(() => void pollHealth(), 5000)
}
function stopHealthPoll() {
  if (healthPollHandle) {
    clearInterval(healthPollHandle)
    healthPollHandle = null
  }
}

import { watch } from 'vue'
watch(
  () => settingsStore.currentTab,
  (tab) => {
    if (tab === 'api') startHealthPoll()
    else stopHealthPoll()
  },
  { immediate: true }
)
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
          class="btn-primary text-sm btn-press"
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
        class="px-3 py-1.5 rounded-md text-sm whitespace-nowrap transition-colors btn-press"
        :class="settingsStore.currentTab === tab.id
          ? 'bg-accent text-white'
          : 'text-text-secondary hover:bg-bg-tertiary'"
        @click="settingsStore.setTab(tab.id)"
      >
        {{ tab.label }}
        <span
          v-if="tab.badge"
          class="ml-1 px-1 rounded text-xxs uppercase font-semibold"
          :class="settingsStore.currentTab === tab.id ? 'bg-white/20' : 'bg-warning/20 text-warning'"
        >{{ tab.badge }}</span>
      </button>
    </div>

    <!-- Tab Content -->
    <div class="flex-1 overflow-y-auto">
      <Transition name="slide-fade" mode="out-in">
        <!-- Performance Settings -->
        <div v-if="settingsStore.currentTab === 'inference'" key="inference" class="space-y-4">
          <div class="card p-4 space-y-4">
            <div class="flex items-center justify-between">
              <div class="flex items-center gap-2">
                <div>
                  <div class="font-medium">Prefer GPU</div>
                  <div v-if="desktop" class="text-sm text-text-secondary">
                    {{ desktop.offload ? 'GPU offload available. Reload the model to apply.' : 'CPU inference only. This runtime reports no GPU offload support.' }}
                  </div>
                  <div v-else class="text-sm text-text-secondary">Use GPU acceleration when available</div>
                </div>
                <HelpIcon text="Uses your graphics card for faster AI responses when available" />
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
              <div class="flex items-center gap-2">
                <div>
                  <div class="font-medium">Fast Loading</div>
                  <div class="text-sm text-text-secondary">Maps model files for faster startup</div>
                </div>
                <HelpIcon text="Maps model files directly into memory for faster startup times" />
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
                <div class="flex items-center gap-2">
                  <span class="font-medium">Threads</span>
                  <HelpIcon v-if="isWindows" text="Auto adjusts threads for CPU cores, available memory, other apps and battery power. Prompt processing can use more threads than generation. A manual count overrides both." />
                  <HelpIcon v-else text="CPU threads for generation. Auto uses one per physical performance core, which is fastest: extra hyperthreads and efficiency cores slow token generation down." />
                </div>
                <span v-if="isWindows && systemStore.liveStats.autoThreads && !settingsStore.data.inference.nThreads" class="text-sm text-text-secondary">
                  Auto · {{ systemStore.liveStats.autoProfile }} · {{ systemStore.liveStats.autoThreads }} generation / {{ systemStore.liveStats.autoPromptThreads }} prompt
                </span>
                <span v-else class="text-sm text-text-secondary">{{ settingsStore.data.inference.nThreads === 0 ? 'Auto (performance cores)' : settingsStore.data.inference.nThreads }}</span>
              </div>
              <input
                type="range"
                :value="settingsStore.data.inference.nThreads"
                min="0"
                max="32"
                class="w-full"
                @input="settingsStore.updateInference('nThreads', Number(($event.target as HTMLInputElement).value))"
              />
            </div>

            <div>
              <div class="flex items-center justify-between mb-2">
                <div class="flex items-center gap-2">
                  <span class="font-medium">Context Size</span>
                  <HelpIcon text="How much conversation history the AI can remember at once" />
                </div>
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
                <div class="flex items-center gap-2">
                  <span class="font-medium">Creativity</span>
                  <HelpIcon text="Lower = more focused responses. Higher = more creative and varied" />
                </div>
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

            <div>
              <div class="flex items-center justify-between mb-2">
                <div class="flex items-center gap-2">
                  <span class="font-medium">Min-P</span>
                  <HelpIcon text="Drops words much less likely than the best one. 0.05 keeps answers coherent at any creativity level." />
                </div>
                <span class="text-sm text-text-secondary">{{ settingsStore.data.inference.minP.toFixed(2) }}</span>
              </div>
              <input
                type="range"
                :value="settingsStore.data.inference.minP * 100"
                min="0"
                max="30"
                class="w-full"
                @input="settingsStore.updateInference('minP', Number(($event.target as HTMLInputElement).value) / 100)"
              />
            </div>

            <div>
              <div class="flex items-center justify-between mb-2">
                <div class="flex items-center gap-2">
                  <span class="font-medium">Top-P</span>
                  <HelpIcon text="Nucleus sampling cut-off. 0.95 is a light safety net; Min-P does most of the filtering." />
                </div>
                <span class="text-sm text-text-secondary">{{ settingsStore.data.inference.topP.toFixed(2) }}</span>
              </div>
              <input
                type="range"
                :value="settingsStore.data.inference.topP * 100"
                min="10"
                max="100"
                class="w-full"
                @input="settingsStore.updateInference('topP', Number(($event.target as HTMLInputElement).value) / 100)"
              />
            </div>

            <div>
              <div class="flex items-center justify-between mb-2">
                <div class="flex items-center gap-2">
                  <span class="font-medium">Repeat Penalty</span>
                  <HelpIcon text="1.00 = off (recommended for modern models: penalties hurt code and lists). Raise to 1.05-1.1 if a small model loops." />
                </div>
                <span class="text-sm text-text-secondary">{{ settingsStore.data.inference.repeatPenalty.toFixed(2) }}</span>
              </div>
              <input
                type="range"
                :value="settingsStore.data.inference.repeatPenalty * 100"
                min="100"
                max="130"
                class="w-full"
                @input="settingsStore.updateInference('repeatPenalty', Number(($event.target as HTMLInputElement).value) / 100)"
              />
            </div>

            <div>
              <div class="flex items-center justify-between mb-2">
                <div class="flex items-center gap-2">
                  <span class="font-medium">Max Response Length</span>
                  <HelpIcon text="Maximum tokens per reply" />
                </div>
                <span class="text-sm text-text-secondary">{{ settingsStore.data.inference.maxTokens }}</span>
              </div>
              <input
                type="range"
                :value="settingsStore.data.inference.maxTokens"
                min="256"
                max="8192"
                step="256"
                class="w-full"
                @input="settingsStore.updateInference('maxTokens', Number(($event.target as HTMLInputElement).value))"
              />
            </div>

            <div class="flex items-center justify-between">
              <div class="flex items-center gap-2">
                <div>
                  <div class="font-medium">Flash Attention</div>
                  <div class="text-sm text-text-secondary">Faster long prompts, required for the 8-bit KV cache</div>
                </div>
              </div>
              <button
                class="w-12 h-6 rounded-full transition-colors relative"
                :class="settingsStore.data.inference.flashAttention ? 'bg-accent' : 'bg-bg-tertiary'"
                @click="settingsStore.updateInference('flashAttention', !settingsStore.data.inference.flashAttention)"
              >
                <span
                  class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
                  :class="settingsStore.data.inference.flashAttention ? 'left-7' : 'left-1'"
                ></span>
              </button>
            </div>

            <div class="flex items-center justify-between">
              <div class="flex items-center gap-2">
                <div>
                  <div class="font-medium">KV Cache Precision</div>
                  <div class="text-sm text-text-secondary">8-bit halves conversation memory with no visible quality loss</div>
                </div>
              </div>
              <select
                class="input w-32"
                :value="settingsStore.data.inference.kvCacheType"
                @change="settingsStore.updateInference('kvCacheType', ($event.target as HTMLSelectElement).value as 'q8_0' | 'f16')"
              >
                <option value="q8_0">8-bit</option>
                <option value="f16">16-bit</option>
              </select>
            </div>
          </div>
        </div>

        <!-- Models Settings -->
        <div v-else-if="settingsStore.currentTab === 'models'" key="models" class="space-y-4">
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

            <div class="flex items-center justify-between">
              <div>
                <div class="font-medium">Reload last model at startup</div>
                <div class="text-sm text-text-secondary">Picks up where you left off</div>
              </div>
              <button
                class="w-12 h-6 rounded-full transition-colors relative"
                :class="settingsStore.data.models.autoLoadLastModel ? 'bg-accent' : 'bg-bg-tertiary'"
                @click="settingsStore.updateModels('autoLoadLastModel', !settingsStore.data.models.autoLoadLastModel)"
              >
                <span
                  class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
                  :class="settingsStore.data.models.autoLoadLastModel ? 'left-7' : 'left-1'"
                ></span>
              </button>
            </div>
          </div>

          <div class="card p-4 flex items-center justify-between">
            <div>
              <div class="font-medium">Voice input (Whisper base.en)</div>
              <div class="text-sm text-text-secondary">
                {{ whisperReady ? 'Installed: hold the mic button in Chat to dictate.' : 'Offline speech-to-text, 148 MB download.' }}
              </div>
            </div>
            <button
              v-if="!whisperReady"
              class="btn-primary btn-press text-sm"
              :disabled="whisperDownloading"
              @click="downloadWhisper"
            >
              {{ whisperDownloading ? `Downloading ${whisperProgress.toFixed(0)}%` : 'Download' }}
            </button>
            <span v-else class="text-success text-sm">Ready</span>
          </div>
        </div>

        <!-- Storage Settings -->
        <div v-else-if="settingsStore.currentTab === 'storage'" key="storage" class="space-y-4">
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

        <!-- Document Processing Settings -->
        <div v-else-if="settingsStore.currentTab === 'chunking'" key="chunking" class="space-y-4">
          <div class="card p-4 space-y-4">
            <div>
              <div class="flex items-center justify-between mb-2">
                <div class="flex items-center gap-2">
                  <span class="font-medium">Section Size</span>
                  <HelpIcon text="How large each document section is when processing" />
                </div>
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
                <div class="flex items-center gap-2">
                  <span class="font-medium">Section Overlap</span>
                  <HelpIcon text="How much adjacent sections overlap to preserve context" />
                </div>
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

        <!-- Search Settings -->
        <div v-else-if="settingsStore.currentTab === 'retrieval'" key="retrieval" class="space-y-4">
          <div class="card p-4 space-y-4">
            <div>
              <div class="flex items-center justify-between mb-2">
                <div class="flex items-center gap-2">
                  <span class="font-medium">Text Match Weight</span>
                  <HelpIcon text="How much weight to give exact text matches when searching" />
                </div>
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
                <div class="flex items-center gap-2">
                  <span class="font-medium">Meaning Match Weight</span>
                  <HelpIcon text="How much weight to give meaning-based matches when searching" />
                </div>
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
                <div class="flex items-center gap-2">
                  <span class="font-medium">Number of Results</span>
                  <HelpIcon text="How many document sections to retrieve when searching" />
                </div>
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
        <div v-else-if="settingsStore.currentTab === 'api'" key="api" class="space-y-4">
          <div class="card p-4 space-y-4">
            <div class="flex items-center justify-between">
              <div class="flex items-center gap-3">
                <div>
                  <div class="font-medium flex items-center gap-2">
                    Enable API
                    <span
                      v-if="apiHealthOk === true"
                      class="inline-flex items-center gap-1 text-xs text-success"
                    >
                      <span class="w-1.5 h-1.5 rounded-full bg-success"></span>
                      live
                    </span>
                    <span
                      v-else-if="apiHealthOk === false && settingsStore.data.api.apiEnabled"
                      class="inline-flex items-center gap-1 text-xs text-error"
                    >
                      <span class="w-1.5 h-1.5 rounded-full bg-error"></span>
                      unreachable
                    </span>
                  </div>
                  <div class="text-sm text-text-secondary">
                    Start the local HTTP API server<template v-if="settingsStore.data.remote.enabled">
                      (kept running while Remote access is on)</template>
                  </div>
                </div>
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

          <div class="card p-4 space-y-3">
            <div class="flex items-center gap-2">
              <span class="font-medium">Bearer auth token</span>
              <HelpIcon text="Empty = no auth. Set to require Authorization: Bearer &lt;token&gt; on every API call." />
            </div>
            <div class="flex gap-2">
              <input
                :value="settingsStore.data.api.authToken"
                type="password"
                class="input flex-1 font-mono"
                placeholder="(no auth)"
                @input="settingsStore.updateApi('authToken', ($event.target as HTMLInputElement).value)"
              />
              <button class="btn-secondary text-sm" @click="regenerateAuthToken">Regenerate</button>
              <button
                class="btn-ghost text-sm"
                :disabled="!settingsStore.data.api.authToken"
                @click="copyAuthToken"
              >
                Copy
              </button>
            </div>
          </div>

          <div class="card p-4 space-y-3">
            <div class="flex items-center gap-2">
              <span class="font-medium">CORS allowlist</span>
              <HelpIcon text="Add origins that may call the API from a browser. Use '*' to allow any origin." />
            </div>
            <div class="flex flex-wrap gap-2">
              <span
                v-for="(o, i) in settingsStore.data.api.corsOrigins"
                :key="`${o}-${i}`"
                class="px-2 py-1 rounded bg-bg-tertiary text-sm flex items-center gap-2"
              >
                <span class="font-mono">{{ o }}</span>
                <button
                  class="text-text-secondary hover:text-error"
                  @click="removeCorsOrigin(i)"
                >
                  ×
                </button>
              </span>
            </div>
            <div class="flex gap-2">
              <input
                v-model="newCorsOrigin"
                class="input flex-1 font-mono"
                placeholder="http://localhost:5173"
                @keyup.enter="addCorsOrigin"
              />
              <button class="btn-secondary text-sm" @click="addCorsOrigin">Add</button>
            </div>
          </div>
        </div>

        <!-- Remote access (beta) -->
        <div v-else-if="settingsStore.currentTab === 'remote'" key="remote">
          <RemoteAccessPanel />
        </div>

        <!-- Tools Settings -->
        <div v-else-if="settingsStore.currentTab === 'tools'" key="tools" class="space-y-4">
          <div class="card p-4 space-y-4">
            <div>
              <div class="font-medium mb-1">Built-in tools</div>
              <div class="text-sm text-text-secondary mb-3">
                Tools the model can call locally. Enable only what you need.
              </div>
            </div>
            <div class="space-y-3">
              <div class="flex items-center justify-between">
                <div>
                  <div class="font-medium">Calculator</div>
                  <div class="text-sm text-text-secondary">Math expressions</div>
                </div>
                <button
                  class="w-12 h-6 rounded-full transition-colors relative"
                  :class="settingsStore.data.tools.enableCalculator ? 'bg-accent' : 'bg-bg-tertiary'"
                  @click="settingsStore.updateTools('enableCalculator', !settingsStore.data.tools.enableCalculator)"
                >
                  <span class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
                    :class="settingsStore.data.tools.enableCalculator ? 'left-7' : 'left-1'"></span>
                </button>
              </div>
              <div class="flex items-center justify-between">
                <div>
                  <div class="font-medium">Web search + URL fetch</div>
                  <div class="text-sm text-text-secondary">DuckDuckGo HTML; Brave API if a key is set</div>
                </div>
                <button
                  class="w-12 h-6 rounded-full transition-colors relative"
                  :class="settingsStore.data.tools.enableWebSearch ? 'bg-accent' : 'bg-bg-tertiary'"
                  @click="settingsStore.updateTools('enableWebSearch', !settingsStore.data.tools.enableWebSearch)"
                >
                  <span class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
                    :class="settingsStore.data.tools.enableWebSearch ? 'left-7' : 'left-1'"></span>
                </button>
              </div>
              <div v-if="settingsStore.data.tools.enableWebSearch">
                <label class="font-medium block mb-2 text-sm">Brave Search API key (optional)</label>
                <input
                  :value="settingsStore.data.tools.braveApiKey"
                  type="password"
                  class="input w-full font-mono"
                  placeholder="(falls back to DuckDuckGo if empty)"
                  @input="settingsStore.updateTools('braveApiKey', ($event.target as HTMLInputElement).value)"
                />
              </div>
              <div class="flex items-center justify-between">
                <div>
                  <div class="font-medium">File tools</div>
                  <div class="text-sm text-text-secondary">
                    Read/write inside <code>~/.clowd/workspace</code>
                  </div>
                </div>
                <button
                  class="w-12 h-6 rounded-full transition-colors relative"
                  :class="settingsStore.data.tools.enableFileTools ? 'bg-accent' : 'bg-bg-tertiary'"
                  @click="settingsStore.updateTools('enableFileTools', !settingsStore.data.tools.enableFileTools)"
                >
                  <span class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
                    :class="settingsStore.data.tools.enableFileTools ? 'left-7' : 'left-1'"></span>
                </button>
              </div>
            </div>
          </div>

          <PluginDirectory v-if="isWindows" :offline="settingsStore.data.privacy.offlineMode" @review="openServerModal" />
          <div class="card p-4 space-y-3">
            <div class="flex items-center justify-between">
              <div>
                <div class="font-medium">MCP servers</div>
                <div class="text-sm text-text-secondary">
                  Spawn external tool servers over stdio
                </div>
              </div>
              <button class="btn-secondary text-sm" @click="openServerModal()">Add</button>
            </div>

            <div
              v-if="settingsStore.data.tools.mcpServers.length === 0"
              class="text-sm text-text-secondary py-2 text-center"
            >
              No MCP servers configured.
            </div>

            <div
              v-for="(server, i) in settingsStore.data.tools.mcpServers"
              :key="`${server.name}-${i}`"
              class="flex items-center gap-3 p-2 rounded bg-bg-tertiary/40"
            >
              <div class="flex-1 min-w-0">
                <div class="font-medium text-sm">{{ server.name }}</div>
                <div class="text-xs text-text-secondary font-mono truncate">
                  {{ server.command }} {{ server.args.join(' ') }}
                </div>
              </div>
              <button class="btn-ghost text-xs" @click="testServer(server)">Test</button>
              <button class="btn-ghost text-xs" @click="openServerModal(server, i)">Edit</button>
              <button class="btn-ghost text-xs text-error" @click="removeServer(i)">Remove</button>
            </div>
          </div>

          <div class="card p-4 space-y-3">
            <div>
              <div class="flex items-center justify-between mb-2">
                <span class="font-medium">Max tool turns per message</span>
                <span class="text-sm text-text-secondary">{{ settingsStore.data.tools.maxToolTurns }}</span>
              </div>
              <input
                type="range"
                :value="settingsStore.data.tools.maxToolTurns"
                min="1"
                max="10"
                class="w-full"
                @input="settingsStore.updateTools('maxToolTurns', Number(($event.target as HTMLInputElement).value))"
              />
              <div class="text-xs text-text-secondary mt-1">
                Hard cap on how many times the model can call tools in a single user message.
              </div>
            </div>
            <button class="btn-secondary text-sm" @click="reloadTools">Apply changes (reload)</button>
          </div>
        </div>

        <!-- Privacy Settings -->
        <div v-else-if="settingsStore.currentTab === 'privacy'" key="privacy" class="space-y-4">
          <div class="card p-4 space-y-4">
            <div class="flex items-center justify-between opacity-70">
              <div>
                <div class="font-medium">Telemetry</div>
                <div class="text-sm text-text-secondary">
                  Clowd does not collect telemetry. This switch is locked off.
                </div>
              </div>
              <span class="px-2 py-1 text-xs rounded bg-bg-tertiary">Off</span>
            </div>
            <div class="flex items-center justify-between">
              <div>
                <div class="font-medium">Offline mode</div>
                <div class="text-sm text-text-secondary">
                  Block all outbound HTTP (model downloads, web search).
                </div>
              </div>
              <button
                class="w-12 h-6 rounded-full transition-colors relative"
                :class="settingsStore.data.privacy.offlineMode ? 'bg-accent' : 'bg-bg-tertiary'"
                @click="settingsStore.updatePrivacy('offlineMode', !settingsStore.data.privacy.offlineMode)"
              >
                <span class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
                  :class="settingsStore.data.privacy.offlineMode ? 'left-7' : 'left-1'"></span>
              </button>
            </div>
          </div>
        </div>

        <!-- Appearance Settings -->
        <div v-else-if="settingsStore.currentTab === 'appearance'" key="appearance" class="space-y-4">
          <section v-if="desktop" aria-labelledby="windows-updates" class="card p-4 space-y-2">
            <div class="flex flex-wrap items-center justify-between gap-3">
              <h3 id="windows-updates" class="font-medium selectable">Clowd {{ desktop.version }}<span v-if="desktop.revision"> · local build {{ desktop.revision }}</span></h3>
              <button class="btn-secondary text-sm" :disabled="checkingUpdate || settingsStore.data.privacy.offlineMode" @click="checkForUpdate">
                {{ checkingUpdate ? 'Checking…' : 'Check for updates' }}
              </button>
            </div>
            <p v-if="settingsStore.data.privacy.offlineMode" class="text-sm text-text-secondary">
              Offline mode is on. To check GitHub, turn it off in Privacy and save.
            </p>
            <template v-else>
              <p class="text-sm text-text-secondary" role="status" :aria-busy="checkingUpdate">
                {{ release ? (release.newer ? `Clowd ${release.version} is available.` : `No newer stable version. Latest release: ${release.version}.`) : 'Check GitHub for a stable Windows release. Updates are installed manually.' }}
              </p>
              <p v-if="release?.newer" class="text-sm text-text-secondary">
                Choose the same installer type (EXE or MSI). Verify the publisher and SHA256SUMS.txt before quitting Clowd from the tray. Follow Windows security prompts.
              </p>
              <button class="text-sm underline" @click="openReleases">Open latest release in browser</button>
            </template>
          </section>
          <div v-if="desktop" class="card p-4 space-y-2">
            <label class="flex items-center gap-2 font-medium">
              <input type="checkbox" :checked="desktop.startup === true"
                :disabled="changingStartup || desktop.startup === null" @change="toggleStartup" />
              Start Clowd when I sign in to Windows
            </label>
            <p class="text-sm text-text-secondary">
              {{ desktop.startup === null ? 'Startup folder unavailable. Check shell:startup for an existing shortcut.' : 'Applies immediately for this Windows account.' }}
              Closing the window keeps Clowd in the tray. Right-click the icon to quit.
            </p>
          </div>
          <div class="card p-4 space-y-4">
            <div>
              <label class="font-medium block mb-2">Theme</label>
              <select
                :value="settingsStore.data.appearance.theme"
                class="input w-full"
                @change="settingsStore.updateAppearance('theme', ($event.target as HTMLSelectElement).value as 'dark' | 'light' | 'system')"
              >
                <option value="system">System</option>
                <option value="light">Light</option>
                <option value="dark">Dark</option>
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
      </Transition>
    </div>

    <!-- MCP server modal -->
    <div
      v-if="editingServer"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/60"
      @click.self="closeServerModal"
    >
      <div class="card w-[520px] max-w-[92vw] max-h-[80vh] overflow-y-auto p-5 space-y-4">
        <div class="flex items-center justify-between">
          <h2 class="text-lg font-semibold">
            {{ editingIndex === null ? 'Add' : 'Edit' }} MCP server
          </h2>
          <button class="btn-ghost" @click="closeServerModal">×</button>
        </div>

        <div>
          <label class="font-medium text-sm block mb-1">Name</label>
          <input
            v-model="editingServer.name"
            type="text"
            class="input w-full"
            placeholder="e.g. filesystem"
          />
        </div>

        <div>
          <label class="font-medium text-sm block mb-1">Command</label>
          <input
            v-model="editingServer.command"
            type="text"
            class="input w-full font-mono"
            placeholder="npx"
          />
        </div>

        <div>
          <div class="flex items-center justify-between mb-1">
            <label class="font-medium text-sm">Arguments</label>
          </div>
          <div class="space-y-1 mb-2">
            <div
              v-for="(arg, i) in editingServer.args"
              :key="i"
              class="flex items-center gap-2"
            >
              <code class="flex-1 px-2 py-1 bg-bg-tertiary rounded text-xs">{{ arg }}</code>
              <button class="btn-ghost text-xs text-error" @click="removeArg(i)">Remove</button>
            </div>
          </div>
          <div class="flex gap-2">
            <input
              v-model="newArg"
              type="text"
              class="input flex-1 font-mono text-sm"
              placeholder="-y @modelcontextprotocol/server-filesystem"
              @keyup.enter="addArg"
            />
            <button class="btn-secondary text-sm" @click="addArg">Add</button>
          </div>
        </div>

        <div>
          <label class="font-medium text-sm block mb-1">Environment variables</label>
          <div class="space-y-1 mb-2">
            <div
              v-for="(value, key) in editingServer.env"
              :key="key"
              class="flex items-center gap-2"
            >
              <code class="flex-1 px-2 py-1 bg-bg-tertiary rounded text-xs">
                {{ key }}={{ value }}
              </code>
              <button class="btn-ghost text-xs text-error" @click="removeEnvVar(key)">
                Remove
              </button>
            </div>
          </div>
          <div class="flex gap-2">
            <input
              v-model="newEnvKey"
              type="text"
              class="input flex-1 font-mono text-sm"
              placeholder="KEY"
            />
            <input
              v-model="newEnvValue"
              type="text"
              class="input flex-1 font-mono text-sm"
              placeholder="value"
            />
            <button class="btn-secondary text-sm" @click="addEnvVar">Add</button>
          </div>
        </div>

        <p v-if="isWindows" class="text-sm text-warning">Test runs this program immediately, even when disabled. Enabled programs run with your Windows account permissions when tools load.</p>
        <div class="flex items-center gap-2">
          <input
            id="server-enabled"
            v-model="editingServer.enabled"
            type="checkbox"
          />
          <label for="server-enabled" class="text-sm">Enabled</label>
        </div>

        <div class="flex items-center justify-end gap-2 pt-2 border-t border-border">
          <button class="btn-ghost" @click="closeServerModal">Cancel</button>
          <button class="btn-secondary" @click="testServer(editingServer)">Test</button>
          <button class="btn-primary" @click="saveServer">Save</button>
        </div>
      </div>
    </div>
  </div>
</template>
