<script setup lang="ts">
import { useRouter, useRoute } from 'vue-router'
import NavItem from './NavItem.vue'
import StatusBar from './StatusBar.vue'
import { isWindows } from '@/services/windows'

const router = useRouter()
const route = useRoute()

const navItems = [
  { name: 'chat', label: 'Chat', icon: 'chat' },
  ...(isWindows ? [{ name: 'desktop', label: 'Desktop', icon: 'desktop' }] : []),
  { name: 'coding', label: 'Coding', icon: 'code' },
  { name: 'documents', label: 'Documents', icon: 'file' },
  { name: 'models', label: 'Models', icon: 'cube' },
  { name: 'settings', label: 'Settings', icon: 'settings' },
]

function navigate(name: string) {
  router.push({ name })
}
</script>

<template>
  <aside class="w-[220px] h-full bg-bg-secondary border-r border-border flex flex-col">
    <!-- Logo -->
    <div class="p-4 flex items-center gap-2" :data-tauri-drag-region="isWindows ? 'deep' : undefined">
      <div class="w-8 h-8 bg-accent/20 rounded-lg flex items-center justify-center">
        <svg class="w-5 h-5 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 15a4 4 0 004 4h9a5 5 0 10-.1-9.999 5.002 5.002 0 10-9.78 2.096A4.001 4.001 0 003 15z" />
        </svg>
      </div>
      <span class="text-lg font-semibold text-text-primary">clowd</span>
    </div>

    <!-- Navigation -->
    <nav class="flex-1 px-3 py-2 space-y-1">
      <NavItem
        v-for="item in navItems"
        :key="item.name"
        :label="item.label"
        :icon="item.icon"
        :active="route.name === item.name"
        @click="navigate(item.name)"
      />
    </nav>

    <!-- Keyboard Hint -->
    <div class="px-4 pb-1">
      <span class="text-xxs text-text-secondary/40">
        <kbd class="px-1 py-0.5 rounded bg-bg-tertiary text-text-secondary/60">Alt+K</kbd> for commands
      </span>
    </div>

    <!-- Status Bar -->
    <StatusBar />
  </aside>
</template>
