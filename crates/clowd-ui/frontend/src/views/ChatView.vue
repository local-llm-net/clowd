<script setup lang="ts">
import { nextTick, onMounted, onBeforeUnmount, ref, watch } from 'vue'
import { isWindows } from '@/services/windows'
import { open as openFileDialog } from '@tauri-apps/plugin-dialog'
import { invoke } from '@tauri-apps/api/core'
import { useChatStore } from '@/stores/chat'
import { useModelsStore } from '@/stores/models'
import { stopSpeech } from '@/services/speech'
import { useToolsStore } from '@/stores/tools'
import { useToastStore } from '@/stores/toast'
import { useAppStore } from '@/stores/app'
import { useAutoScroll } from '@/composables/useAutoScroll'
import { blobToWav16k, useRecorder } from '@/composables/useRecorder'
import MessageBubble from '@/components/MessageBubble.vue'
import ConfirmDialog from '@/components/ui/ConfirmDialog.vue'
import type { Attachment } from '@/types'

const chatStore = useChatStore()
const models = useModelsStore()
const toolsStore = useToolsStore()
const toastStore = useToastStore()
const appStore = useAppStore()
const recorder = useRecorder()
const whisperAvailable = ref(false)
const isTranscribing = ref(false)
const messagesContainer = ref<HTMLElement | null>(null)
const inputEl = ref<HTMLTextAreaElement | null>(null)

// Session delete/rename UI state
const confirmDeleteOpen = ref(false)
const pendingDeleteId = ref<string | null>(null)
const editingSessionId = ref<string | null>(null)
const editingTitle = ref('')

function requestDeleteSession(id: string) {
  pendingDeleteId.value = id
  confirmDeleteOpen.value = true
}

async function confirmDeleteSession() {
  if (pendingDeleteId.value) {
    try {
      await chatStore.deleteSession(pendingDeleteId.value)
    } catch {
      toastStore.error('Failed to delete conversation')
    }
  }
  confirmDeleteOpen.value = false
  pendingDeleteId.value = null
}

function cancelDeleteSession() {
  confirmDeleteOpen.value = false
  pendingDeleteId.value = null
}

function startRename(id: string, currentTitle: string) {
  editingSessionId.value = id
  editingTitle.value = currentTitle
}

async function commitRename(id: string) {
  const title = editingTitle.value.trim()
  editingSessionId.value = null
  const session = chatStore.sessions.find((s) => s.id === id)
  if (!title || (session && session.title === title)) return
  try {
    await chatStore.renameSession(id, title)
  } catch {
    toastStore.error('Failed to rename conversation')
  }
}

function cancelRename() {
  editingSessionId.value = null
}

// Auto-focus + select the rename input when it mounts.
const vFocus = {
  mounted(el: HTMLInputElement) {
    el.focus()
    el.select()
  },
}

const { isAtBottom, scrollToBottom, maybeStick, attach, detach } =
  useAutoScroll(messagesContainer, 100)

onMounted(async () => {
  if (isWindows) void models.loadModels()
  await chatStore.loadSessions()
  if (!isWindows) await chatStore.setupListeners()
  await toolsStore.refresh()
  try {
    whisperAvailable.value = await invoke<boolean>('has_whisper_model')
  } catch {
    whisperAvailable.value = false
  }
  attach()
})

// Push-to-talk state: if the button is released before recorder.start()
// resolves, `stopRequested` makes the pending start stop immediately so the
// mic never gets stuck open.
const isStartingRecording = ref(false)
const stopRequested = ref(false)

async function startRecording() {
  if (isStartingRecording.value || recorder.isRecording.value) return
  isStartingRecording.value = true
  stopRequested.value = false
  try {
    await recorder.start()
    window.addEventListener('pointerup', onGlobalPointerUp)
    // If release happened during startup, stop now.
    if (stopRequested.value) {
      await stopRecordingAndTranscribe()
    }
  } catch (e) {
    toastStore.error(`Mic error: ${e}`)
  } finally {
    isStartingRecording.value = false
  }
}

function onGlobalPointerUp() {
  void stopRecordingAndTranscribe()
}

function requestStopRecording() {
  // Called on button mouseup/leave. Defer to the pending start if still spinning up.
  if (isStartingRecording.value) {
    stopRequested.value = true
    return
  }
  void stopRecordingAndTranscribe()
}

async function stopRecordingAndTranscribe() {
  window.removeEventListener('pointerup', onGlobalPointerUp)
  if (!recorder.isRecording.value) return
  isTranscribing.value = true
  try {
    const blob = await recorder.stop()
    if (!blob || blob.size === 0) {
      isTranscribing.value = false
      return
    }
    const bytes = await blobToWav16k(blob)
    const result = await invoke<{ text: string }>('transcribe_audio_blob', {
      bytes: Array.from(bytes),
      language: null,
    })
    if (result.text) {
      chatStore.inputText = chatStore.inputText
        ? `${chatStore.inputText} ${result.text}`
        : result.text
    }
  } catch (e) {
    toastStore.error(`Transcription failed: ${e}`)
  } finally {
    isTranscribing.value = false
  }
}

onBeforeUnmount(() => {
  detach()
  if (!isWindows) chatStore.teardownListeners()
  window.removeEventListener('pointerup', onGlobalPointerUp)
})

// Stick to bottom whenever streaming content lands.
watch(
  () => [chatStore.messages.length, chatStore.messages.at(-1)?.content],
  async () => {
    await nextTick()
    maybeStick()
  },
  { flush: 'post' }
)

// Snap-to-bottom when switching sessions.
watch(
  () => chatStore.currentSessionId,
  async () => {
    if (isWindows) stopSpeech()
    await nextTick()
    scrollToBottom('auto')
  }
)

async function openFilePicker() {
  try {
    const selected = await openFileDialog({
      multiple: true,
      filters: [
        {
          name: 'Documents & Images',
          extensions: ['pdf', 'txt', 'md', 'png', 'jpg', 'jpeg', 'gif', 'webp'],
        },
      ],
    })
    if (selected) {
      const files = Array.isArray(selected) ? selected : [selected]
      for (const filePath of files) {
        const name = filePath.split(/[\\/]/).pop() || 'file'
        const ext = name.split('.').pop()?.toLowerCase() || ''
        const attachment: Attachment = { path: filePath, name, size: 'N/A', format: ext }
        chatStore.addAttachment(attachment)
      }
    }
  } catch (error) {
    console.error('Failed to open file picker:', error)
  }
}

async function chooseProjector(att: Attachment) {
  const modelPath = models.loadedModelId
  if (!modelPath) return
  try {
    const projector = await openFileDialog({
      title: 'Select the matching mmproj GGUF for this model',
      filters: [{ name: 'Vision projector', extensions: ['gguf'] }],
    })
    if (!projector || typeof projector !== 'string') return
    if (!/mmproj.*\.gguf$/i.test(projector.split(/[\\/]/).pop() ?? '') || projector === modelPath) {
      toastStore.error('Choose the matching mmproj GGUF, separate from the chat model.')
      return
    }
    att.vision = { projector, modelPath }
  } catch { toastStore.error('Could not choose a projector.') }
}

async function swap(event: Event) {
  const select = event.target as HTMLSelectElement
  const next = select.value
  select.value = models.loadedModelId ?? ''
  if (next) await models.loadModel(next).catch(() => {})
}

function formatAttachmentName(name: string): string {
  return name.length > 20 ? name.substring(0, 17) + '...' : name
}

function getAttachmentIcon(format: string): string {
  const imageFormats = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp']
  if (imageFormats.includes(format.toLowerCase())) {
    return 'M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z'
  }
  return 'M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z'
}

async function handleSend() {
  await chatStore.sendMessage()
  await nextTick()
  inputEl.value?.focus()
}

const PROMPT_STARTERS: { title: string; subtitle: string; prompt: string }[] = [
  {
    title: 'Summarize a document',
    subtitle: 'Paste or attach text; get a concise digest.',
    prompt: 'Summarize the following text in 5 bullet points:\n\n',
  },
  {
    title: 'Explain code',
    subtitle: 'Walk through a function or file.',
    prompt: 'Explain what this code does, step by step:\n\n```\n\n```',
  },
  {
    title: 'Draft a reply',
    subtitle: 'Write a thoughtful response.',
    prompt: 'Draft a polite, concise reply to this message:\n\n',
  },
  {
    title: 'Brainstorm',
    subtitle: 'Generate ideas around a topic.',
    prompt: 'Brainstorm 10 distinct ideas for: ',
  },
]

async function usePromptStarter(prompt: string) {
  if (!chatStore.currentSessionId) {
    await chatStore.createSession()
  }
  chatStore.inputText = prompt
  await nextTick()
  inputEl.value?.focus()
}

function onKeydown(e: KeyboardEvent) {
  if (e.key === 'Enter' && !e.shiftKey) {
    e.preventDefault()
    void handleSend()
  } else if (e.key === 'Escape' && chatStore.isGenerating) {
    e.preventDefault()
    chatStore.stopGeneration()
  }
}
</script>

<template>
  <div class="flex h-full">
    <!-- Sessions Sidebar -->
    <div class="w-[220px] border-r border-border flex flex-col">
      <div class="p-3 border-b border-border flex items-center justify-between">
        <span class="text-sm font-medium">History</span>
        <button
          class="btn-icon text-accent btn-press"
          title="New conversation"
          @click="chatStore.createSession"
        >
          <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
          </svg>
        </button>
      </div>

      <div class="flex-1 overflow-y-auto p-2 space-y-1">
        <TransitionGroup name="list">
          <div
            v-for="session in chatStore.sessions"
            :key="session.id"
            class="group relative w-full rounded-lg text-sm transition-colors cursor-pointer"
            :class="
              session.isActive
                ? 'bg-bg-tertiary text-text-primary'
                : 'text-text-secondary hover:bg-bg-tertiary/50'
            "
            @click="chatStore.selectSession(session.id)"
          >
            <div class="px-3 py-2 pr-8">
              <input
                v-if="editingSessionId === session.id"
                v-model="editingTitle"
                class="w-full bg-transparent border-b border-accent outline-none text-text-primary"
                @click.stop
                @keydown.enter.prevent="commitRename(session.id)"
                @keydown.esc.prevent="cancelRename"
                @blur="commitRename(session.id)"
                v-focus
              />
              <div
                v-else
                class="truncate"
                @dblclick.stop="startRename(session.id, session.title)"
                title="Double-click to rename"
              >
                {{ session.title }}
              </div>
              <div class="text-xxs text-text-secondary/60 mt-0.5">{{ session.updatedAt }}</div>
            </div>
            <button
              v-if="editingSessionId !== session.id"
              class="absolute top-1.5 right-1.5 p-1 rounded opacity-0 group-hover:opacity-100 text-text-secondary hover:text-error transition-all"
              title="Delete conversation"
              @click.stop="requestDeleteSession(session.id)"
            >
              <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
              </svg>
            </button>
          </div>
        </TransitionGroup>

        <div
          v-if="chatStore.sessions.length === 0"
          class="text-center text-text-secondary/50 text-sm py-8"
        >
          No conversations yet
        </div>
      </div>
    </div>

    <!-- Chat Area -->
    <div class="flex-1 flex flex-col relative min-w-0">
      <div v-if="isWindows && models.models.length" class="flex flex-wrap gap-2 items-center px-4 py-2 border-b border-border text-xs">
        <label for="chat-model">Chat model</label>
        <select id="chat-model" class="input max-w-[50%] text-xs" :value="models.loadedModelId ?? ''"
          :disabled="!!models.loadingModelId || chatStore.isGenerating || models.isLoading" @change="swap">
          <option value="" disabled>Choose a model</option>
          <option v-for="model in models.models" :key="model.id" :value="model.id" :title="model.id">{{ model.name }} · {{ model.size }}</option>
        </select>
        <span role="status" class="text-text-secondary">{{ models.loadingModelId ? 'Changing model…' : 'Shared by chat and local API' }}</span>
        <router-link class="text-accent ml-auto" to="/models">Manage models</router-link>
      </div>
      <!-- No model yet: point to the Models tab -->
      <div
        v-if="!appStore.modelLoaded"
        class="mx-4 mt-4 px-4 py-3 rounded-lg border border-border bg-bg-secondary flex items-center justify-between gap-3 text-sm"
      >
        <span class="text-text-secondary">
          {{ appStore.statusText.startsWith('Loading') ? appStore.statusText : 'No model loaded. Download the recommended Qwen3.5 4B (2.7 GB) or load a GGUF you already have.' }}
        </span>
        <router-link to="/models" class="btn-primary btn-press text-sm whitespace-nowrap">Choose a model</router-link>
      </div>
      <!-- Messages -->
      <div
        ref="messagesContainer"
        class="flex-1 overflow-y-auto px-4 pt-4 pb-2 space-y-4 scroll-smooth"
      >
        <template v-if="chatStore.hasActiveSession">
          <MessageBubble
            v-for="message in chatStore.messages"
            :key="message.id"
            :message="message"
          />
          <div v-if="chatStore.messages.length === 0" class="pt-6">
            <div class="text-center text-text-secondary text-sm mb-4">
              Pick a starter, or type your own message below.
            </div>
            <div class="grid grid-cols-2 gap-2 max-w-2xl mx-auto">
              <button
                v-for="s in PROMPT_STARTERS"
                :key="s.title"
                class="text-left p-3 rounded-xl border border-border bg-bg-secondary/40 hover:bg-bg-tertiary/60 transition-colors"
                @click="usePromptStarter(s.prompt)"
              >
                <div class="text-sm font-medium text-text-primary">{{ s.title }}</div>
                <div class="text-xs text-text-secondary mt-0.5">{{ s.subtitle }}</div>
              </button>
            </div>
          </div>
        </template>

        <div
          v-else
          class="flex flex-col items-center justify-center h-full text-text-secondary animate-fadeIn"
        >
          <div class="w-16 h-16 mb-4 rounded-2xl bg-accent/10 flex items-center justify-center">
            <svg class="w-8 h-8 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M8 12h.01M12 12h.01M16 12h.01M21 12c0 4.418-4.03 8-9 8a9.863 9.863 0 01-4.255-.949L3 20l1.395-3.72C3.512 15.042 3 13.574 3 12c0-4.418 4.03-8 9-8s9 3.582 9 8z" />
            </svg>
          </div>
          <h2 class="text-lg font-semibold text-text-primary mb-1">Start a Conversation</h2>
          <p class="text-sm mb-4">Ask questions, get help, or just chat with your local model.</p>
          <button class="btn-primary btn-press text-sm" @click="chatStore.createSession">
            New Conversation
          </button>
        </div>
      </div>

      <!-- Jump-to-bottom pill -->
      <button
        v-if="chatStore.hasActiveSession && !isAtBottom"
        class="absolute bottom-[120px] right-6 px-3 py-1.5 rounded-full bg-bg-tertiary/90 backdrop-blur border border-border text-xs text-text-primary shadow-lg flex items-center gap-1.5 hover:bg-bg-tertiary"
        @click="scrollToBottom('smooth')"
      >
        <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 14l-7 7m0 0l-7-7m7 7V3" />
        </svg>
        Jump to latest
      </button>

      <!-- Input Area -->
      <div class="p-4 border-t border-border bg-bg-primary/40">
        <!-- Attachment Preview -->
        <div v-if="chatStore.pendingAttachments.length > 0" class="flex flex-wrap gap-2 mb-3">
          <div
            v-for="att in chatStore.pendingAttachments"
            :key="att.path"
            class="flex items-center gap-2 px-2 py-1 bg-bg-tertiary rounded-lg text-sm"
          >
            <svg class="w-4 h-4 text-text-secondary" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" :d="getAttachmentIcon(att.format)" />
            </svg>
            <span class="text-text-primary">{{ formatAttachmentName(att.name) }}</span>
            <template v-if="isWindows && ['jpg','jpeg','png','webp'].includes(att.format)">
              <button class="text-xs text-accent" :disabled="!models.loadedModelId || !!models.loadingModelId" @click="chooseProjector(att)">
                {{ att.vision ? 'Change projector' : 'Use vision…' }}
              </button>
              <button v-if="att.vision" class="text-xs" @click="att.vision = undefined">Use OCR</button>
            </template>
            <button
              class="text-text-secondary hover:text-error transition-colors"
              @click="chatStore.removeAttachment(att.path)"
            >
              <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
              </svg>
            </button>
          </div>
          <p v-if="isWindows && chatStore.pendingAttachments.some(a => ['jpg','jpeg','png','webp'].includes(a.format))" class="w-full text-xs text-text-secondary break-all">
            {{ chatStore.pendingAttachments.some(a => a.vision)
              ? `Vision · ${chatStore.pendingAttachments.find(a => a.vision)?.vision?.projector.split(/[\\/]/).pop()} · One image per message.`
              : 'OCR reads text. For pictures, load a vision model and choose its matching mmproj GGUF.' }}
          </p>
        </div>

        <div class="flex items-center gap-2 mb-2 min-h-[20px]">
          <button
            class="px-2 py-1 text-xs rounded btn-press"
            :class="
              chatStore.ragEnabled
                ? 'bg-accent text-white'
                : 'bg-bg-tertiary text-text-secondary'
            "
            @click="chatStore.toggleRag"
          >
            Smart Search {{ chatStore.ragEnabled ? 'ON' : 'OFF' }}
          </button>
          <span
            v-if="toolsStore.hasAny"
            class="px-2 py-1 text-xs rounded bg-bg-tertiary text-text-secondary flex items-center gap-1"
            :title="toolsStore.tools.map((t) => t.name).join(', ')"
          >
            <svg class="w-3 h-3" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path stroke-linecap="round" stroke-linejoin="round" d="M14.7 6.3a4 4 0 015.7 5.7l-1.4 1.4-5.7-5.7L14.7 6.3zM3 21l4-1 11-11-3-3-11 11-1 4z" />
            </svg>
            {{ toolsStore.count }} {{ toolsStore.count === 1 ? 'tool' : 'tools' }}
          </span>
          <button
            v-if="chatStore.messages.some(m => m.role === 'assistant')"
            class="px-2 py-1 text-xs rounded btn-press bg-bg-tertiary text-text-secondary hover:text-text-primary"
            :disabled="chatStore.isGenerating"
            @click="chatStore.regenerateLast"
            title="Regenerate the last assistant response"
          >
            Regenerate
          </button>
          <span
            v-if="chatStore.isGenerating"
            class="text-xs text-text-secondary flex items-center gap-1.5 ml-auto"
          >
            <span class="w-1.5 h-1.5 bg-accent rounded-full animate-pulse"></span>
            Generating
            <span v-if="chatStore.tokensPerSecond > 0" class="font-mono text-text-secondary/80">
              · {{ chatStore.tokensPerSecond.toFixed(1) }} tok/s
            </span>
            <span class="text-text-secondary/60">· Esc to stop</span>
          </span>
        </div>

        <div class="flex gap-2 items-end">
          <button
            class="btn-icon text-text-secondary hover:text-accent btn-press"
            :disabled="!chatStore.hasActiveSession || chatStore.isGenerating"
            @click="openFilePicker"
            title="Attach files"
          >
            <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15.172 7l-6.586 6.586a2 2 0 102.828 2.828l6.414-6.586a4 4 0 00-5.656-5.656l-6.415 6.585a6 6 0 108.486 8.486L20.5 13" />
            </svg>
          </button>
          <button
            v-if="whisperAvailable"
            class="btn-icon btn-press transition-colors"
            :class="recorder.isRecording.value ? 'text-error animate-pulse' : 'text-text-secondary hover:text-accent'"
            :disabled="!chatStore.hasActiveSession || chatStore.isGenerating || isTranscribing"
            :title="recorder.isRecording.value ? 'Release to transcribe' : 'Hold to record (Whisper)'"
            @mousedown.prevent="startRecording"
            @mouseup.prevent="requestStopRecording"
            @mouseleave="(recorder.isRecording.value || isStartingRecording) && requestStopRecording()"
          >
            <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2"
                d="M19 11a7 7 0 11-14 0M12 18.5V21m-4 0h8M12 2a3 3 0 00-3 3v6a3 3 0 006 0V5a3 3 0 00-3-3z" />
            </svg>
          </button>
          <textarea
            ref="inputEl"
            v-model="chatStore.inputText"
            rows="1"
            class="input flex-1 resize-none min-h-[40px] max-h-[200px] py-2"
            placeholder="Type a message — Enter to send, Shift+Enter for newline"
            :disabled="!chatStore.hasActiveSession || chatStore.isGenerating"
            @keydown="onKeydown"
          />
          <button
            v-if="chatStore.isGenerating"
            class="btn-secondary btn-press"
            @click="chatStore.stopGeneration"
            title="Stop (Esc)"
          >
            Stop
          </button>
          <button
            v-else
            class="btn-primary btn-press"
            :disabled="!chatStore.hasActiveSession || !chatStore.inputText.trim() || (isWindows && !!models.loadingModelId)"
            @click="handleSend"
          >
            Send
          </button>
        </div>
      </div>
    </div>

    <!-- Confirm Delete Session Dialog -->
    <ConfirmDialog
      :open="confirmDeleteOpen"
      title="Delete Conversation"
      message="Are you sure you want to delete this conversation? This action cannot be undone."
      confirm-label="Delete"
      :danger="true"
      @confirm="confirmDeleteSession"
      @cancel="cancelDeleteSession"
    />
  </div>
</template>
