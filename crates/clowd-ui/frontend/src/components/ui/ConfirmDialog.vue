<script setup lang="ts">
withDefaults(defineProps<{
  open: boolean
  title: string
  message: string
  confirmLabel?: string
  cancelLabel?: string
  danger?: boolean
}>(), {
  confirmLabel: 'Confirm',
  cancelLabel: 'Cancel',
  danger: false,
})

const emit = defineEmits<{
  confirm: []
  cancel: []
}>()
</script>

<template>
  <Teleport to="body">
    <Transition name="fade">
      <div
        v-if="open"
        class="fixed inset-0 z-[90] flex items-center justify-center bg-black/60 backdrop-blur-sm"
        @click.self="emit('cancel')"
      >
        <Transition name="pop" appear>
          <div v-if="open" class="bg-bg-secondary border border-border rounded-xl shadow-2xl max-w-md w-full mx-4 p-6">
            <h3 class="text-lg font-semibold mb-2">{{ title }}</h3>
            <p class="text-sm text-text-secondary mb-6">{{ message }}</p>
            <div class="flex justify-end gap-3">
              <button class="btn-secondary text-sm" @click="emit('cancel')">
                {{ cancelLabel }}
              </button>
              <button
                class="text-sm px-4 py-2 rounded-md font-medium transition-colors btn-press"
                :class="danger
                  ? 'bg-error text-white hover:bg-error/80'
                  : 'bg-accent text-white hover:bg-accent-hover'"
                @click="emit('confirm')"
              >
                {{ confirmLabel }}
              </button>
            </div>
          </div>
        </Transition>
      </div>
    </Transition>
  </Teleport>
</template>
