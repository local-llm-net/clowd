<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useRouter } from 'vue-router'
import { useAppStore } from '@/stores/app'
import { useChatStore } from '@/stores/chat'

const router = useRouter()
const app = useAppStore()
const chat = useChatStore()
const request = ref('')
const web = ref('')
const busy = ref(false)
const status = ref('')
const windows = ref<[string,string][]>([])
const showWindows = ref(false)
const shortcuts = {
  explorer: 'File Explorer', calculator: 'Calculator', notepad: 'Notepad', paint: 'Paint',
  settings: 'Windows Settings', sound: 'Sound settings', display: 'Display settings',
  folder: 'Choose a folder in Explorer', documents: 'Review and organize documents',
}
const actions = { ...shortcuts, search: 'Search DuckDuckGo in your browser', browser: 'Open in default browser',
  reader: 'Read in Clowd', switch: 'Choose an open window' }
type Action = keyof typeof actions
const proposal = ref<{ action: Action; value: string }>()

async function suggest() {
  busy.value = true
  status.value = ''
  proposal.value = undefined
  try {
    const answer = await invoke<string>('desktop_suggest', { task: 'action', input: request.value })
    const choice = JSON.parse(answer.slice(answer.indexOf('{'), answer.lastIndexOf('}') + 1))
    if (!Object.prototype.hasOwnProperty.call(actions, choice?.action) || typeof choice.action !== 'string') throw new Error()
    const value = ['browser','reader','search','switch'].includes(choice.action) ? String(choice.value ?? '').trim() : ''
    if (['browser','reader'].includes(choice.action)) {
      const url = new URL(value)
      if (url.protocol !== 'https:' || !request.value.includes(value)) throw new Error()
    }
    proposal.value = { action: choice.action as Action, value }
  } catch (e) {
    status.value = typeof e === 'string' ? e : 'No supported action found. Try a direct request or use the controls below.'
  } finally { busy.value = false }
}

async function run(action: Action, value = '') {
  proposal.value = undefined
  busy.value = true
  status.value = ''
  try {
    if (action === 'documents') await router.push('/documents?folder=1')
    else if (action === 'switch') {
      const all = await invoke<[string,string][]>('desktop_windows')
      windows.value = all.filter(([,title]) => title.toLowerCase().includes(value.toLowerCase()))
      showWindows.value = true
    } else {
      await invoke('desktop_open', { action, value: value.trim() })
    }
  } catch (e) { status.value = String(e) }
  finally { busy.value = false }
}
async function focus(id: string, title: string) {
  try {
    await invoke('focus_desktop_window', { id, title })
    showWindows.value = false
    windows.value = []
  } catch (e) { status.value = String(e) }
}
</script>

<template>
  <div class="h-full overflow-auto p-5">
    <div class="max-w-3xl mx-auto space-y-4 text-sm">
      <h1 class="text-xl font-semibold">Desktop</h1>
      <section class="card p-4 space-y-3">
        <h2 class="font-medium">What would you like to do?</h2>
        <form class="flex gap-2" @submit.prevent="suggest">
          <input v-model="request" :disabled="busy" class="input flex-1 min-w-0" aria-label="Desktop request"
            placeholder="Try “Open sound settings” or “Switch to Word”" maxlength="1000" @input="proposal = undefined">
          <button class="btn-primary" :disabled="busy || !request.trim() || chat.isGenerating || !app.modelLoaded">
            {{ busy ? 'Working…' : 'Suggest action' }}
          </button>
        </form>
        <p class="text-xs text-text-secondary">
          <router-link v-if="!app.modelLoaded" class="text-accent" to="/models">Load a model to get suggestions. </router-link>
          The model sees your request. You review each suggestion before it runs.
        </p>
        <div v-if="proposal" class="bg-bg-tertiary rounded-lg p-3 space-y-2">
          <p class="font-medium">{{ actions[proposal.action] }}</p>
          <p v-if="proposal.value" class="break-all selectable">{{ proposal.value }}</p>
          <button class="btn-secondary mr-2" @click="proposal = undefined">Cancel</button>
          <button class="btn-primary" @click="run(proposal.action,proposal.value)">Approve once</button>
        </div>
      </section>
      <p role="status" v-if="status" class="text-warning">{{ status }}</p>
      <section class="card p-4 space-y-3">
        <h2 class="font-medium">Browse the web</h2>
        <input class="input w-full" v-model="web" placeholder="Search words or https://example.com" aria-label="Search words or HTTPS address">
        <div class="flex flex-wrap gap-2">
          <button class="btn-secondary" :disabled="busy || !web.trim()" @click="run('search',web)">Search DuckDuckGo</button>
          <button class="btn-secondary" :disabled="busy || !web.startsWith('https://')" @click="run('browser',web)">Open in browser</button>
          <button class="btn-secondary" :disabled="busy || !web.startsWith('https://')" @click="run('reader',web)">Read in Clowd</button>
        </div>
        <p class="text-xs text-text-secondary">Search opens your default browser. Clowd’s reader loads public text and links and can summarize them locally.</p>
      </section>
      <section class="card p-4 space-y-3">
        <h2 class="font-medium">Apps and files</h2>
        <div class="flex gap-2 flex-wrap">
          <button v-for="(label,id) in shortcuts" :key="id" class="btn-secondary" :disabled="busy" @click="run(id)">{{ label }}</button>
        </div>
        <button class="btn-secondary" :disabled="busy" @click="run('switch')">{{ showWindows ? 'Refresh windows' : 'Switch windows…' }}</button>
        <div v-if="showWindows" class="space-y-1">
          <button class="btn-ghost" @click="showWindows = false; windows = []">Hide window titles</button>
          <p v-if="!windows.length">No matching windows. Refresh to show all.</p>
          <button v-for="[id,title] in windows" :key="id" class="btn-ghost block truncate w-full text-left" @click="focus(id,title)">{{ title }}</button>
        </div>
      </section>
    </div>
  </div>
</template>
