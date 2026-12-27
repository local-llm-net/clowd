<script setup lang="ts">
import { useToastStore } from '@/stores/toast'
import { isWindows } from '@/services/windows'
import type { ToastType } from '@/stores/toast'

const toastStore = useToastStore()

const typeStyles: Record<ToastType, string> = {
  success: 'border-success/50 bg-success/10',
  error: 'border-error/50 bg-error/10',
  info: 'border-info/50 bg-info/10',
  warning: 'border-warning/50 bg-warning/10',
}

const typeIcons: Record<ToastType, string> = {
  success: 'M5 13l4 4L19 7',
  error: 'M6 18L18 6M6 6l12 12',
  info: 'M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z',
  warning: 'M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z',
}

const typeIconColors: Record<ToastType, string> = {
  success: 'text-success',
  error: 'text-error',
  info: 'text-info',
  warning: 'text-warning',
}
</script>

<template>
  <div
    class="fixed right-4 z-[100] flex flex-col gap-2 max-w-sm"
    :class="isWindows ? 'top-10' : 'top-4'"
    role="status"
    aria-live="polite"
    aria-atomic="true"
  >
    <TransitionGroup name="list">
      <div
        v-for="toast in toastStore.toasts"
        :key="toast.id"
        class="flex items-start gap-3 px-4 py-3 rounded-lg border shadow-lg cursor-pointer bg-bg-secondary animate-toastIn"
        :class="typeStyles[toast.type]"
        @click="toastStore.dismiss(toast.id)"
        @mouseenter="toastStore.pause(toast.id)"
        @mouseleave="toastStore.resume(toast.id)"
      >
        <svg
          class="w-5 h-5 flex-shrink-0 mt-0.5"
          :class="typeIconColors[toast.type]"
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
        >
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" :d="typeIcons[toast.type]" />
        </svg>
        <span class="text-sm text-text-primary">{{ toast.message }}</span>
      </div>
    </TransitionGroup>
  </div>
</template>
