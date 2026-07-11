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

interface TimerState {
  handle: ReturnType<typeof setTimeout>
  remaining: number
  startedAt: number
}

export const useToastStore = defineStore('toast', () => {
  const toasts = ref<Toast[]>([])
  const timers = new Map<number, TimerState>()

  function scheduleDismiss(id: number, delay: number) {
    const handle = setTimeout(() => dismiss(id), delay)
    timers.set(id, { handle, remaining: delay, startedAt: Date.now() })
  }

  function add(type: ToastType, message: string, duration = 4000) {
    const id = nextId++
    toasts.value.push({ id, type, message, duration })

    if (duration > 0) {
      scheduleDismiss(id, duration)
    }
  }

  // Pause a toast's auto-dismiss timer (e.g. while the cursor hovers it).
  function pause(id: number) {
    const timer = timers.get(id)
    if (!timer) return
    clearTimeout(timer.handle)
    timer.remaining -= Date.now() - timer.startedAt
  }

  // Resume a paused toast's auto-dismiss timer.
  function resume(id: number) {
    const timer = timers.get(id)
    if (!timer) return
    scheduleDismiss(id, Math.max(timer.remaining, 0))
  }

  function dismiss(id: number) {
    const timer = timers.get(id)
    if (timer) {
      clearTimeout(timer.handle)
      timers.delete(id)
    }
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
    pause,
    resume,
    success,
    error,
    info,
    warning,
  }
})
