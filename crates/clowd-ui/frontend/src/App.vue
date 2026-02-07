<script setup lang="ts">
import { onMounted } from 'vue'
import { useSystemStore } from '@/stores/system'
import Sidebar from '@/components/layout/Sidebar.vue'

const systemStore = useSystemStore()

onMounted(async () => {
  // Initialize system info and start stats polling
  await systemStore.loadSystemInfo()
  systemStore.startStatsPolling()
})
</script>

<template>
  <div class="flex h-screen overflow-hidden">
    <!-- Sidebar -->
    <Sidebar />

    <!-- Main content -->
    <main class="flex-1 overflow-hidden">
      <router-view />
    </main>
  </div>
</template>
