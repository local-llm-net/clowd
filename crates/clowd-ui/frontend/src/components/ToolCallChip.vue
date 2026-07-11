<script setup lang="ts">
import { computed, ref } from 'vue'
import type { ToolInvocation } from '@/types'

const props = defineProps<{
  call: ToolInvocation
}>()

const expanded = ref(false)

const statusClass = computed(() => {
  switch (props.call.status) {
    case 'ok':
      return 'tc-ok'
    case 'error':
      return 'tc-error'
    default:
      return 'tc-running'
  }
})

const label = computed(() => {
  switch (props.call.status) {
    case 'ok':
      return `Used ${props.call.name}`
    case 'error':
      return `${props.call.name} failed`
    default:
      return `Running ${props.call.name}…`
  }
})

const argsPreview = computed(() => {
  try {
    const s = JSON.stringify(props.call.arguments)
    return s.length > 80 ? s.slice(0, 77) + '…' : s
  } catch {
    return ''
  }
})
</script>

<template>
  <div class="tool-chip" :class="statusClass">
    <button class="tc-head" @click="expanded = !expanded">
      <span class="tc-dot" />
      <span class="tc-label">{{ label }}</span>
      <span v-if="argsPreview" class="tc-args">{{ argsPreview }}</span>
      <svg
        class="tc-caret"
        :style="expanded ? 'transform: rotate(90deg)' : ''"
        viewBox="0 0 24 24"
        width="12"
        height="12"
      >
        <path
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          d="M9 6l6 6-6 6"
        />
      </svg>
    </button>
    <div v-if="expanded" class="tc-body">
      <div class="tc-section">
        <div class="tc-section-title">Arguments</div>
        <pre>{{ JSON.stringify(call.arguments, null, 2) }}</pre>
      </div>
      <div v-if="call.content" class="tc-section">
        <div class="tc-section-title">Result</div>
        <pre>{{ call.content }}</pre>
      </div>
    </div>
  </div>
</template>

<style scoped>
.tool-chip {
  margin: 0.4em 0;
  border-radius: 8px;
  border: 1px solid rgba(255, 255, 255, 0.1);
  background: rgba(255, 255, 255, 0.025);
  font-size: 0.85rem;
  overflow: hidden;
}

.tc-head {
  display: flex;
  align-items: center;
  gap: 0.5em;
  padding: 0.35em 0.7em;
  width: 100%;
  background: transparent;
  border: 0;
  color: var(--text-secondary, #9ca3af);
  cursor: pointer;
  text-align: left;
}

.tc-head:hover {
  background: rgba(255, 255, 255, 0.04);
}

.tc-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex: none;
}

.tc-running .tc-dot {
  background: #f59e0b;
  animation: pulse 1.2s ease-in-out infinite;
}

.tc-ok .tc-dot {
  background: #22c55e;
}

.tc-error .tc-dot {
  background: #ef4444;
}

@keyframes pulse {
  0%,
  100% {
    opacity: 1;
  }
  50% {
    opacity: 0.3;
  }
}

.tc-label {
  font-weight: 500;
  color: var(--text-primary, #f3f4f6);
}

.tc-args {
  font-family: 'SF Mono', 'JetBrains Mono', Menlo, Consolas, monospace;
  font-size: 0.75rem;
  color: var(--text-secondary, #9ca3af);
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tc-caret {
  transition: transform 120ms ease;
  flex: none;
  color: var(--text-secondary, #9ca3af);
}

.tc-body {
  padding: 0.5em 0.7em;
  border-top: 1px solid rgba(255, 255, 255, 0.08);
  background: rgba(0, 0, 0, 0.25);
}

.tc-section + .tc-section {
  margin-top: 0.6em;
}

.tc-section-title {
  font-size: 0.7rem;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--text-secondary, #9ca3af);
  margin-bottom: 0.25em;
}

.tc-body pre {
  margin: 0;
  padding: 0.4em 0.6em;
  background: rgba(0, 0, 0, 0.3);
  border-radius: 4px;
  font-family: 'SF Mono', 'JetBrains Mono', Menlo, Consolas, monospace;
  font-size: 0.78rem;
  white-space: pre-wrap;
  word-break: break-word;
  color: #e6e6e6;
  max-height: 240px;
  overflow: auto;
}
</style>
