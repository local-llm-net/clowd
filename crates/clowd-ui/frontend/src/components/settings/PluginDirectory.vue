<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import type { McpServerEntry } from '@/types'

defineProps<{ offline: boolean }>()
const emit = defineEmits<{ review: [server: McpServerEntry] }>()
interface Listing { name: string; version: string; description: string; packages: string[] }
const query = ref('')
const results = ref<Listing[]>([])
const status = ref('')
const busy = ref(false)

async function search() {
  busy.value = true
  results.value = []
  status.value = 'Searching…'
  try {
    results.value = await invoke<Listing[]>('search_plugins', { query: query.value.trim() })
    status.value = results.value.length ? '' : 'No local stdio packages in the first 50 results. Try a more specific name.'
  } catch (e) { status.value = String(e) }
  finally { busy.value = false }
}

async function review(item: Listing) {
  try {
    const command = await open({ title: 'Choose an installed MCP server you trust', filters: [{name: 'Windows application', extensions: ['exe']}] })
    if (typeof command !== 'string') return
    const name = item.name.split('/').pop()?.replace(/[^A-Za-z0-9_-]/g, '') || 'plugin'
    emit('review', {name, command, args: [], env: {}, enabled: false})
  } catch { status.value = 'Could not choose an application.' }
}
</script>
<template>
  <details class="card p-4 text-sm">
    <summary class="cursor-pointer font-medium">Browse MCP plugins</summary>
    <div class="mt-3 space-y-3">
      <p class="text-text-secondary">Search sends your keywords to the public MCP Registry. Listings are third-party software. Verify the publisher and install separately. Connect only a trusted local program.</p>
      <p v-if="offline">Online search is off in offline mode.</p>
      <form v-else class="flex gap-2" @submit.prevent="search">
        <input v-model="query" class="input flex-1" aria-label="Search MCP plugins" placeholder="Try memory or filesystem" maxlength="80" :disabled="busy">
        <button class="btn-secondary" :disabled="busy || query.trim().length < 2">Search registry</button>
      </form>
      <p role="status">{{ status }}</p>
      <div class="max-h-80 overflow-auto divide-y divide-border">
        <section v-for="item in results" :key="item.name" class="py-3 break-all space-y-2">
          <strong>{{ item.name }} · {{ item.version }}</strong>
          <p>{{ item.description }}</p>
          <p class="selectable text-xs text-text-secondary">{{ item.packages.join(' · ') }}</p>
          <button class="btn-secondary" @click="review(item)">Connect installed app…</button>
        </section>
      </div>
    </div>
  </details>
</template>
