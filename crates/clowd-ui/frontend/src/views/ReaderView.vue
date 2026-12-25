<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

interface Page { url: string; text: string; links: [string,string][] }
const page = ref<Page>()
const address = ref('')
const filter = ref('')
const recommendation = ref<[string,string]>()
const summary = ref('')
const error = ref('')
const busy = ref(false)
const history = ref<string[]>([])
const links = computed(() => page.value?.links.filter(([label,url]) =>
  `${label} ${url}`.toLowerCase().includes(filter.value.toLowerCase())))
let sequence = 0
async function go(url: string, back = false) {
  const current = ++sequence
  busy.value = true
  error.value = ''
  address.value = url
  try {
    const next = await invoke<Page>('read_public_page', { address: url })
    if (current !== sequence) return
    if (back) history.value.pop()
    else if (page.value && page.value.url !== url) history.value.push(page.value.url)
    page.value = next
    summary.value = ''
    filter.value = ''
    recommendation.value = undefined
    document.querySelector('article')?.scrollTo(0,0)
  } catch (e) { if (current === sequence) error.value = String(e) }
  finally { if (current === sequence) busy.value = false }
}
async function suggestLink() {
  if (!page.value) return
  const current = ++sequence
  busy.value = true
  recommendation.value = undefined
  error.value = ''
  try {
    const choices = page.value.links.map(([label],i) => `${i+1}: ${label}`)
    const input = `Goal: ${filter.value}\nLinks:\n${choices.join('\n')}`
    const number = await invoke<string>('desktop_suggest', { task: 'link', input })
    if (current !== sequence) return
    const index = Number(number) - 1
    if (Number.isInteger(index)) recommendation.value = page.value.links[index]
    if (!recommendation.value) error.value = 'No matching link suggested.'
  } catch (e) { if (current === sequence) error.value = String(e) }
  finally { if (current === sequence) busy.value = false }
}
async function summarize() {
  if (!page.value) return
  const current = ++sequence
  busy.value = true
  error.value = ''
  try {
    const answer = await invoke<string>('desktop_suggest',{ task:'summary', input:page.value.text.slice(0,10000) })
    if (current === sequence) {
      summary.value = answer
      document.querySelector('article')?.scrollTo(0,0)
    }
  } catch (e) { if (current === sequence) error.value = String(e) }
  finally { if (current === sequence) busy.value = false }
}
onMounted(async () => {
  await listen<string>('reader:open', e => void go(e.payload))
  const initial = (window as Window & {__CLOWD_READER_URL__?:string}).__CLOWD_READER_URL__
  if (initial) void go(initial)
})
</script>
<template>
  <main class="flex flex-col gap-3 h-screen bg-bg-primary text-text-primary text-sm p-4">
    <form class="flex gap-2" @submit.prevent="go(address)">
      <button type="button" class="btn-secondary" :disabled="busy || !history.length" @click="go(history[history.length-1],true)">Back</button>
      <input v-model="address" class="input flex-1 min-w-0" :disabled="busy" aria-label="HTTPS address">
      <button class="btn-primary" :disabled="busy">Open</button>
      <button type="button" class="btn-secondary" :disabled="busy || !page?.text.trim()" @click="summarize">Summarize locally</button>
    </form>
    <p role="status">{{ busy ? 'Working…' : error }}</p>
    <div v-if="page" class="grid grid-cols-[minmax(0,2fr)_minmax(0,1fr)] gap-4 min-h-0">
      <article class="overflow-auto selectable break-words space-y-4 leading-relaxed">
        <p class="break-all text-accent">{{ page.url }}</p>
        <div v-if="summary" class="card p-4 whitespace-pre-wrap"><strong>AI summary · first 10,000 characters</strong><p>{{ summary }}</p></div>
        <p class="whitespace-pre-wrap">{{ page.text.trim() || 'No readable text. Try the site in your default browser.' }}</p>
      </article>
      <aside class="overflow-auto space-y-2">
        <input v-model="filter" class="input w-full" placeholder="Find a link" aria-label="Find a link" :disabled="busy" @input="recommendation = undefined">
        <button class="btn-secondary" :disabled="busy || !filter.trim() || !page.links.length" @click="suggestLink">Suggest a link</button>
        <button v-if="recommendation" class="card p-2 block w-full text-left break-all" :disabled="busy" @click="go(recommendation[1])">
          Open suggestion: {{ recommendation[0] }}<span class="block text-xs">{{ recommendation[1] }}</span>
        </button>
        <button v-for="([label,url],i) in links" :key="i" :disabled="busy" class="card p-2 block w-full text-left break-all" @click="go(url)">
          {{ label }}<span class="block text-xs text-text-secondary">{{ url }}</span>
        </button>
      </aside>
    </div>
  </main>
</template>
