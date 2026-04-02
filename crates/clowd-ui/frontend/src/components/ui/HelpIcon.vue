<script setup lang="ts">
import Tooltip from './Tooltip.vue'

defineProps<{
  text: string
  position?: 'top' | 'bottom' | 'left' | 'right'
}>()
</script>

<template>
  <Tooltip :text="text" :position="position || 'top'">
    <span class="inline-flex items-center justify-center w-4 h-4 rounded-full bg-bg-tertiary text-text-secondary text-xxs cursor-help hover:bg-border hover:text-text-primary transition-colors">
      ?
    </span>
  </Tooltip>
</template>
