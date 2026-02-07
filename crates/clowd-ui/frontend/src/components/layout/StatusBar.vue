<script setup lang="ts">
import { useAppStore } from '@/stores/app'
import { useSystemStore } from '@/stores/system'

const appStore = useAppStore()
const systemStore = useSystemStore()
</script>

<template>
  <div class="p-3 border-t border-border space-y-2">
    <!-- Model Status -->
    <div class="flex items-center gap-2 text-xs">
      <span
        class="status-dot"
        :class="appStore.modelLoaded ? 'status-dot-success' : 'status-dot-inactive'"
      ></span>
      <span class="text-text-secondary truncate">
        {{ appStore.modelLoaded ? appStore.currentModelName || 'Model loaded' : 'No model loaded' }}
      </span>
    </div>

    <!-- Embedding Status -->
    <div class="flex items-center gap-2 text-xs">
      <span
        class="status-dot"
        :class="appStore.embeddingModelLoaded ? 'status-dot-success' : 'status-dot-inactive'"
      ></span>
      <span class="text-text-secondary">
        {{ appStore.embeddingModelLoaded ? 'Embeddings ready' : 'No embedding model' }}
      </span>
    </div>

    <!-- Status Text -->
    <div class="text-xs text-text-secondary/70 truncate">
      {{ appStore.statusText }}
    </div>

    <!-- System Stats -->
    <div class="pt-2 border-t border-border/50 grid grid-cols-3 gap-1 text-xxs text-text-secondary/60">
      <div class="text-center">
        <div class="font-medium">CPU</div>
        <div>{{ systemStore.liveStats.cpuUsage }}</div>
      </div>
      <div class="text-center">
        <div class="font-medium">RAM</div>
        <div>{{ systemStore.liveStats.ramUsage }}</div>
      </div>
      <div class="text-center">
        <div class="font-medium">Disk</div>
        <div>{{ systemStore.liveStats.storageFree }}</div>
      </div>
    </div>
  </div>
</template>
