<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { useSystemStore } from '@/stores/system'
import Sidebar from '@/components/layout/Sidebar.vue'
import ToastContainer from '@/components/ui/ToastContainer.vue'
import CommandPalette from '@/components/ui/CommandPalette.vue'

const systemStore = useSystemStore()
const showCommandPalette = ref(false)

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
  await systemStore.loadSystemInfo()
  systemStore.startStatsPolling()
  window.addEventListener('keydown', handleKeydown)
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown)
})
</script>

<template>
  <div class="flex h-screen overflow-hidden">
    <!-- Sidebar -->
    <Sidebar />

    <!-- Main content -->
    <main class="flex-1 overflow-hidden">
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
