<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { useSystemStore } from '@/stores/system'
import { useSettingsStore } from '@/stores/settings'
import { useAppStore } from '@/stores/app'
import { useModelsStore } from '@/stores/models'
import { useToastStore } from '@/stores/toast'
import { isWindows, syncWindowsTheme } from '@/services/windows'
import { useChatStore } from '@/stores/chat'
import router from '@/router'
import Sidebar from '@/components/layout/Sidebar.vue'
import WindowControls from '@/components/layout/WindowControls.vue'
import ToastContainer from '@/components/ui/ToastContainer.vue'
import CommandPalette from '@/components/ui/CommandPalette.vue'

const systemStore = useSystemStore()
const settingsStore = useSettingsStore()
const appStore = useAppStore()
const modelsStore = useModelsStore()
const toastStore = useToastStore()
const showCommandPalette = ref(false)
const frameless = ref(false)
const unlisten: UnlistenFn[] = []

async function setupWindowsTray() {
  const chat = useChatStore()
  await chat.setupListeners()
  unlisten.push(chat.teardownListeners)
  unlisten.push(await listen<string>('tray:action', async ({ payload }) => {
    if (payload === 'stop') {
      if (chat.isGenerating) await chat.stopGeneration()
      return
    }
    showCommandPalette.value = false
    if (payload === 'new_chat' || payload === 'models' || payload === 'connections') {
      if (router.currentRoute.value.path === '/settings' && settingsStore.hasUnsavedChanges) {
        toastStore.info('Save or discard your settings before leaving this page.')
        return
      }
      if (payload === 'connections') {
        await router.push('/coding?tab=api')
      } else if (payload === 'models') {
        await router.push('/models')
      } else if (!chat.isGenerating) {
        try {
          await chat.createSession()
          await router.push('/chat')
        } catch {
          toastStore.error('Could not start a new conversation.')
        }
      }
    } else {
      if (payload === 'updates') settingsStore.setTab('appearance')
      if (payload === 'performance') settingsStore.setTab('inference')
      await router.push('/settings')
    }
  }))
  unlisten.push(watch(
    [() => appStore.currentModelName, () => chat.isGenerating,
      () => settingsStore.savedThreads, () => systemStore.liveStats.autoProfile] as const,
    ([model, generating, manualThreads]) => {
      void invoke('windows_tray_status', { model, generating, manualThreads }).catch(console.warn)
    },
    { immediate: true },
  ))
}

// Theme: "system" follows the OS (live), "light"/"dark" force it.
const darkQuery = window.matchMedia('(prefers-color-scheme: dark)')
function applyTheme() {
  const theme = settingsStore.data.appearance.theme || 'system'
  const dark = theme === 'dark' || (theme === 'system' && darkQuery.matches)
  document.documentElement.classList.toggle('dark', dark)
  localStorage.setItem('clowd-theme', theme)
  if (isWindows) void syncWindowsTheme(theme).catch(console.warn)
}
watch(() => settingsStore.data.appearance.theme, applyTheme)
darkQuery.addEventListener('change', applyTheme)

// The backend reloads the last model in the background at startup.
async function showRestoreError() {
  if (!isWindows) return
  const message = await invoke<string | null>('windows_restore_error')
  if (message) toastStore.error(`Could not restore the last model: ${message}`)
}

async function syncLoadedModel() {
  const name = await invoke<string | null>('get_loaded_model').catch(() => null)
  appStore.setModelLoaded(!!name, name ?? undefined)
  if (name) await modelsStore.loadModels()
}

function handleKeydown(e: KeyboardEvent) {
  if (e.altKey && e.key === 'k') {
    e.preventDefault()
    showCommandPalette.value = !showCommandPalette.value
  }
  if (e.key === 'Escape') {
    showCommandPalette.value = false
  }
}

onMounted(async () => {
  if (isWindows) {
    document.documentElement.classList.add('windows-desktop')
    await setupWindowsTray()
  }
  window.addEventListener('keydown', handleKeydown)
  unlisten.push(
    await listen<string>('model:loading', () => appStore.setStatus('Loading last model...')),
    await listen<string>('model:loaded', async (e) => {
      await syncLoadedModel()
      appStore.setStatus('Ready')
      toastStore.success(`${e.payload} loaded`)
    }),
    await listen<string>('model:load-failed', () => {
      appStore.setStatus('Ready')
      void showRestoreError()
    }),
  )
  await settingsStore.loadSettings()
  applyTheme()
  await syncLoadedModel()
  void showRestoreError()
  if (isWindows) systemStore.startStatsPolling()
  await systemStore.loadSystemInfo()
  if (!isWindows) systemStore.startStatsPolling()
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown)
  darkQuery.removeEventListener('change', applyTheme)
  unlisten.forEach((u) => u())
})
</script>

<template>
  <div class="flex h-screen overflow-hidden">
    <!-- Sidebar -->
    <Sidebar />

    <!-- Main content -->
    <main class="flex-1 overflow-hidden" :class="{ 'relative pt-8': frameless }">
      <WindowControls v-if="isWindows" @ready="frameless = true" />
      <router-view v-slot="{ Component }">
        <Transition name="page" mode="out-in">
          <component :is="Component" />
        </Transition>
      </router-view>
    </main>

    <!-- Toast Notifications -->
    <ToastContainer />

    <!-- Command Palette -->
    <CommandPalette v-model:open="showCommandPalette" />
  </div>
</template>
