<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { isWindows } from '@/services/windows'
import { readReply, pauseSpeech, paused, speaker, stopSpeech } from '@/services/speech'
import type { ChatMessage } from '@/types'
import {
  renderMarkdown,
  highlightCodeBlocks,
  attachCopyHandlers,
} from '@/composables/useMarkdown'
import ToolCallChip from './ToolCallChip.vue'

// Strip raw <tool_call>…</tool_call> blocks from the assistant content before
// rendering as markdown — the chips below already convey the same information.
const TOOL_CALL_PATTERN = /<tool_call\b[^>]*>[\s\S]*?<\/tool_call>/g
const TOOL_RESULT_PATTERN = /<tool_result\b[^>]*>[\s\S]*?<\/tool_result>/g

const props = defineProps<{
  message: ChatMessage
}>()

const bodyEl = ref<HTMLElement | null>(null)
const voice = Symbol()
onBeforeUnmount(() => { if (speaker.value === voice) stopSpeech() })

const isUser = computed(() => props.message.role === 'user')
const isAssistant = computed(() => props.message.role === 'assistant')
const isSystem = computed(() => props.message.role === 'system')

const renderedHtml = computed(() => {
  if (isUser.value) return ''
  const cleaned = (props.message.content || '')
    .replace(TOOL_CALL_PATTERN, '')
    .replace(TOOL_RESULT_PATTERN, '')
    .trim()
  return renderMarkdown(cleaned)
})

const toolCalls = computed(() => props.message.toolCalls ?? [])

watch(
  () => props.message.content,
  async () => {
    if (!isAssistant.value) return
    await nextTick()
    const el = bodyEl.value
    if (!el) return
    attachCopyHandlers(el)
    void highlightCodeBlocks(el)
  },
  { immediate: true, flush: 'post' }
)

function copyMessage() {
  navigator.clipboard.writeText(props.message.content || '')
}
</script>

<template>
  <!-- System messages render as a centered, muted notice, not a chat bubble. -->
  <div v-if="isSystem" class="w-full flex justify-center">
    <div class="text-xs text-text-secondary/70 bg-bg-tertiary/40 rounded-full px-3 py-1 max-w-[85%] text-center">
      {{ message.content }}
    </div>
  </div>
  <div
    v-else
    class="group max-w-[85%]"
    :class="isUser ? 'ml-auto' : ''"
  >
    <div
      class="rounded-2xl px-4 py-3 selectable relative"
      :class="
        isUser
          ? 'bg-accent text-white'
          : 'bg-bg-secondary text-text-primary'
      "
    >
      <template v-if="isUser">
        <div class="whitespace-pre-wrap leading-relaxed">{{ message.content }}</div>
      </template>
      <template v-else>
        <ToolCallChip
          v-for="(call, idx) in toolCalls"
          :key="`tc-${idx}`"
          :call="call"
        />
        <div
          ref="bodyEl"
          class="markdown-body leading-relaxed"
          v-html="renderedHtml"
        ></div>
        <span
          v-if="message.isStreaming"
          class="streaming-cursor"
          aria-hidden="true"
        ></span>
      </template>

      <div v-if="isWindows && isAssistant && !message.isStreaming && message.content" class="flex gap-3 mt-2 text-xs text-text-secondary">
        <template v-if="speaker === voice">
          <button class="hover:text-accent" @click="pauseSpeech">{{ paused ? 'Resume' : 'Pause' }}</button>
          <button class="hover:text-accent" @click="stopSpeech">Stop reading</button>
        </template>
        <button v-else class="hover:text-accent" @click="bodyEl && readReply(voice, bodyEl)">Read aloud</button>
      </div>
      <!-- Hover actions -->
      <div
        class="absolute -bottom-2 right-2 opacity-0 group-hover:opacity-100 transition-opacity flex items-center gap-1"
      >
        <button
          class="msg-action"
          title="Copy message"
          @click="copyMessage"
        >
          <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2"
              d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z" />
          </svg>
        </button>
        <slot name="actions" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.streaming-cursor {
  display: inline-block;
  width: 0.55em;
  height: 1em;
  margin-left: 2px;
  vertical-align: text-bottom;
  background: currentColor;
  opacity: 0.75;
  animation: cursor-blink 1s steps(2) infinite;
}

@keyframes cursor-blink {
  50% {
    opacity: 0;
  }
}

.msg-action {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 4px;
  border-radius: 6px;
  background: rgba(15, 15, 15, 0.85);
  color: var(--text-secondary, #9ca3af);
  border: 1px solid rgba(255, 255, 255, 0.08);
  backdrop-filter: blur(6px);
  cursor: pointer;
  transition: color 120ms, background 120ms;
}

.msg-action:hover {
  color: var(--text-primary, #f3f4f6);
  background: rgba(15, 15, 15, 0.95);
}
</style>
