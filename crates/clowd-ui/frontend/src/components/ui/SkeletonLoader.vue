<script setup lang="ts">
withDefaults(defineProps<{
  variant?: 'text' | 'card' | 'avatar'
  lines?: number
}>(), {
  variant: 'text',
  lines: 1,
})
</script>

<template>
  <!-- Text skeleton -->
  <div v-if="variant === 'text'" class="space-y-2">
    <div
      v-for="i in lines"
      :key="i"
      class="skeleton h-4"
      :style="{ width: i === lines ? '60%' : '100%' }"
    ></div>
  </div>

  <!-- Card skeleton -->
  <div v-else-if="variant === 'card'" class="card p-4 space-y-3">
    <div class="skeleton h-5 w-2/3"></div>
    <div class="skeleton h-3 w-full"></div>
    <div class="skeleton h-3 w-4/5"></div>
  </div>

  <!-- Avatar skeleton -->
  <div v-else-if="variant === 'avatar'" class="flex items-center gap-3">
    <div class="skeleton w-10 h-10 rounded-full"></div>
    <div class="flex-1 space-y-2">
      <div class="skeleton h-4 w-1/3"></div>
      <div class="skeleton h-3 w-2/3"></div>
    </div>
  </div>
</template>
