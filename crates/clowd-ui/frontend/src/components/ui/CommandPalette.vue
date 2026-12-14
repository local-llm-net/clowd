<script setup lang="ts">
import { ref, computed, watch, nextTick } from 'vue'
import { useRouter } from 'vue-router'
import { useChatStore } from '@/stores/chat'
import { useCodingStore } from '@/stores/coding'
import { useSettingsStore } from '@/stores/settings'
import { useDocumentsStore } from '@/stores/documents'
import { useToastStore } from '@/stores/toast'
import { open as openFileDialog } from '@tauri-apps/plugin-dialog'

const props = defineProps<{ open: boolean }>()
const emit = defineEmits<{ 'update:open': [value: boolean] }>()

const router = useRouter()
const chatStore = useChatStore()
const codingStore = useCodingStore()
const settingsStore = useSettingsStore()
const documentsStore = useDocumentsStore()
const toastStore = useToastStore()

const searchInput = ref('')
const activeIndex = ref(0)
const inputRef = ref<HTMLInputElement | null>(null)

interface Command {
  id: string
  label: string
  category: 'Navigation' | 'Actions' | 'Quick Settings'
  icon: string
  shortcut?: string
  action: () => void
}

const commands: Command[] = [
  // Navigation
  { id: 'nav-chat', label: 'Go to Chat', category: 'Navigation', icon: 'M8 12h.01M12 12h.01M16 12h.01M21 12c0 4.418-4.03 8-9 8a9.863 9.863 0 01-4.255-.949L3 20l1.395-3.72C3.512 15.042 3 13.574 3 12c0-4.418 4.03-8 9-8s9 3.582 9 8z', action: () => router.push('/chat') },
  { id: 'nav-models', label: 'Go to Models', category: 'Navigation', icon: 'M20 7l-8-4-8 4m16 0l-8 4m8-4v10l-8 4m0-10L4 7m8 4v10M4 7v10l8 4', action: () => router.push('/models') },
  { id: 'nav-documents', label: 'Go to Documents', category: 'Navigation', icon: 'M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z', action: () => router.push('/documents') },
  { id: 'nav-coding', label: 'Go to Coding', category: 'Navigation', icon: 'M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4', action: () => router.push('/coding') },
  { id: 'nav-settings', label: 'Go to Settings', category: 'Navigation', icon: 'M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z', action: () => router.push('/settings') },

  // Actions
  { id: 'act-new-chat', label: 'New Conversation', category: 'Actions', icon: 'M12 4v16m8-8H4', action: () => { router.push('/chat'); chatStore.createSession() } },
  { id: 'act-add-doc', label: 'Add Document', category: 'Actions', icon: 'M12 10v6m0 0l-3-3m3 3l3-3m2 8H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z', action: async () => {
    const selected = await openFileDialog({ multiple: false, filters: [{ name: 'Documents', extensions: ['pdf', 'txt', 'md', 'docx', 'doc', 'html', 'htm'] }] })
    if (selected) {
      router.push('/documents')
      try {
        await documentsStore.addDocument(selected as string)
      } catch {
        toastStore.error('Failed to add document')
      }
    }
  }},
  { id: 'act-start-server', label: 'Start API Server', category: 'Actions', icon: 'M5 12h14M5 12a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v4a2 2 0 01-2 2M5 12a2 2 0 00-2 2v4a2 2 0 002 2h14a2 2 0 002-2v-4a2 2 0 00-2-2', action: () => {
    if (codingStore.isServerRunning) { toastStore.info('API server is already running'); return }
    codingStore.startApiServer()
  } },
  { id: 'act-stop-server', label: 'Stop API Server', category: 'Actions', icon: 'M21 12a9 9 0 11-18 0 9 9 0 0118 0z', action: () => {
    if (!codingStore.isServerRunning) { toastStore.info('API server is not running'); return }
    codingStore.stopApiServer()
  } },
  { id: 'act-load-model', label: 'Load Model', category: 'Actions', icon: 'M20 7l-8-4-8 4m16 0l-8 4m8-4v10l-8 4m0-10L4 7m8 4v10M4 7v10l8 4', action: () => router.push('/models') },
  { id: 'act-save-settings', label: 'Save Settings', category: 'Actions', icon: 'M5 13l4 4L19 7', action: () => {
    if (!settingsStore.hasUnsavedChanges) { toastStore.info('No unsaved changes'); return }
    settingsStore.saveSettings()
  } },

  // Quick Settings
  { id: 'qs-smart-search', label: 'Toggle Smart Search', category: 'Quick Settings', icon: 'M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z', action: () => chatStore.toggleRag() },
  { id: 'qs-gpu', label: 'Toggle GPU', category: 'Quick Settings', icon: 'M9 3v2m6-2v2M9 19v2m6-2v2M5 9H3m2 6H3m18-6h-2m2 6h-2M7 19h10a2 2 0 002-2V7a2 2 0 00-2-2H7a2 2 0 00-2 2v10a2 2 0 002 2zM9 9h6v6H9V9z', action: () => settingsStore.updateInference('preferGpu', !settingsStore.data.inference.preferGpu) },
]

const filteredCommands = computed(() => {
  if (!searchInput.value.trim()) return commands
  const query = searchInput.value.toLowerCase()
  return commands.filter(c =>
    c.label.toLowerCase().includes(query) ||
    c.category.toLowerCase().includes(query)
  )
})

const categories = computed(() => {
  const cats: string[] = []
  for (const cmd of filteredCommands.value) {
    if (!cats.includes(cmd.category)) cats.push(cmd.category)
  }
  return cats
})

function commandsByCategory(category: string) {
  return filteredCommands.value.filter(c => c.category === category)
}

function close() {
  emit('update:open', false)
  searchInput.value = ''
  activeIndex.value = 0
}

function execute(command: Command) {
  command.action()
  close()
}

function handleKeydown(e: KeyboardEvent) {
  if (e.key === 'ArrowDown') {
    e.preventDefault()
    activeIndex.value = Math.min(activeIndex.value + 1, filteredCommands.value.length - 1)
  } else if (e.key === 'ArrowUp') {
    e.preventDefault()
    activeIndex.value = Math.max(activeIndex.value - 1, 0)
  } else if (e.key === 'Enter') {
    e.preventDefault()
    const cmd = filteredCommands.value[activeIndex.value]
    if (cmd) execute(cmd)
  }
}

watch(() => props.open, (val) => {
  if (val) {
    activeIndex.value = 0
    searchInput.value = ''
    nextTick(() => inputRef.value?.focus())
  }
})

watch(searchInput, () => {
  activeIndex.value = 0
})
</script>

<template>
  <Teleport to="body">
    <Transition name="fade">
      <div
        v-if="open"
        class="fixed inset-0 z-[95] flex items-start justify-center pt-[15vh] bg-black/60 backdrop-blur-sm"
        @click.self="close"
        @keydown="handleKeydown"
      >
        <Transition name="pop" appear>
          <div v-if="open" class="bg-bg-secondary border border-border rounded-xl shadow-2xl max-w-lg w-full mx-4 overflow-hidden">
            <!-- Search Input -->
            <div class="flex items-center gap-3 px-4 py-3 border-b border-border">
              <svg class="w-5 h-5 text-text-secondary" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
              </svg>
              <input
                ref="inputRef"
                v-model="searchInput"
                type="text"
                class="flex-1 bg-transparent text-text-primary placeholder-text-secondary/50 outline-none text-sm"
                placeholder="Type a command..."
                @keydown.esc="close"
              />
              <span class="text-xxs text-text-secondary/60 bg-bg-tertiary px-1.5 py-0.5 rounded">Esc</span>
            </div>

            <!-- Command List -->
            <div class="max-h-[50vh] overflow-y-auto py-2">
              <template v-if="filteredCommands.length === 0">
                <div class="px-4 py-8 text-center text-text-secondary text-sm">
                  No commands found
                </div>
              </template>

              <template v-for="category in categories" :key="category">
                <div class="px-4 pt-2 pb-1 text-text-secondary text-xxs uppercase tracking-wider font-medium">
                  {{ category }}
                </div>
                <button
                  v-for="cmd in commandsByCategory(category)"
                  :key="cmd.id"
                  class="w-full flex items-center gap-3 px-4 py-2 text-sm text-left transition-colors"
                  :class="filteredCommands.indexOf(cmd) === activeIndex
                    ? 'bg-accent/10 text-accent'
                    : 'text-text-primary hover:bg-bg-tertiary'"
                  @click="execute(cmd)"
                  @mouseenter="activeIndex = filteredCommands.indexOf(cmd)"
                >
                  <svg class="w-4 h-4 flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                    <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" :d="cmd.icon" />
                  </svg>
                  <span class="flex-1">{{ cmd.label }}</span>
                  <span v-if="cmd.shortcut" class="text-xxs text-text-secondary/60 bg-bg-tertiary px-1.5 py-0.5 rounded">
                    {{ cmd.shortcut }}
                  </span>
                </button>
              </template>
            </div>
          </div>
        </Transition>
      </div>
    </Transition>
  </Teleport>
</template>
