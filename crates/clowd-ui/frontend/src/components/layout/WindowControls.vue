<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'

const emit = defineEmits<{ ready: [] }>()
const appWindow = getCurrentWindow()
const ready = ref(false)
const maximized = ref(false)

async function syncMaximized() {
  maximized.value = await appWindow.isMaximized()
}

onMounted(async () => {
  // Keep the native caption if the webview cannot initialize its replacement.
  try {
    await syncMaximized()
    await appWindow.setDecorations(false)
    ready.value = true
    emit('ready')
    window.addEventListener('resize', syncMaximized)
    await syncMaximized()
  } catch (error) {
    console.warn('Could not initialize Windows controls', error)
  }
})

onUnmounted(() => window.removeEventListener('resize', syncMaximized))
</script>

<template>
  <div v-if="ready" class="absolute inset-x-0 top-0 flex h-8 select-none text-text-primary">
    <div class="flex-1" data-tauri-drag-region />
    <button aria-label="Minimize" title="Minimize" @click="appWindow.minimize()">
      <svg aria-hidden="true" width="10" height="10"><path d="M0 5.5h10" /></svg>
    </button>
    <button
      :aria-label="maximized ? 'Restore down' : 'Maximize'"
      :title="maximized ? 'Restore down' : 'Maximize'"
      @click="appWindow.toggleMaximize()"
    >
      <svg aria-hidden="true" width="10" height="10">
        <path v-if="maximized" d="M.5 2.5h7v7h-7z M2.5 2.5v-2h7v7h-2" />
        <path v-else d="M.5.5h9v9h-9z" />
      </svg>
    </button>
    <button aria-label="Close to tray" title="Close to tray" @click="appWindow.close()">
      <svg aria-hidden="true" width="10" height="10"><path d="M0 0l10 10M10 0L0 10" /></svg>
    </button>
  </div>
</template>

<style scoped>
button {
  @apply grid w-[46px] place-items-center fill-none stroke-current hover:bg-bg-tertiary;
}
button:last-child:hover {
  background: #c42b1c;
  color: white;
}
button:focus-visible {
  outline-offset: -3px;
}
</style>
