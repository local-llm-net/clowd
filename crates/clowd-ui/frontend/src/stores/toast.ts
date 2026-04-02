import { defineStore } from 'pinia'
import { ref } from 'vue'

export type ToastType = 'success' | 'error' | 'info' | 'warning'

export interface Toast {
  id: number
  type: ToastType
  message: string
  duration: number
}

let nextId = 0

export const useToastStore = defineStore('toast', () => {
  const toasts = ref<Toast[]>([])

  function add(type: ToastType, message: string, duration = 4000) {
    const id = nextId++
    toasts.value.push({ id, type, message, duration })

    if (duration > 0) {
      setTimeout(() => {
        dismiss(id)
      }, duration)
    }
  }

  function dismiss(id: number) {
    toasts.value = toasts.value.filter(t => t.id !== id)
  }

  function success(message: string, duration?: number) {
    add('success', message, duration)
  }

  function error(message: string, duration?: number) {
    add('error', message, duration ?? 6000)
  }

  function info(message: string, duration?: number) {
    add('info', message, duration)
  }

  function warning(message: string, duration?: number) {
    add('warning', message, duration ?? 5000)
  }

  return {
    toasts,
    add,
    dismiss,
    success,
    error,
    info,
    warning,
  }
})
