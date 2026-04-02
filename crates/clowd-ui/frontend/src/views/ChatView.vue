<script setup lang="ts">
import { onMounted } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { useChatStore } from '@/stores/chat'
import type { Attachment } from '@/types'

const chatStore = useChatStore()

onMounted(async () => {
  await chatStore.loadSessions()
  await chatStore.setupListeners()
})

async function openFilePicker() {
  try {
    const selected = await open({
      multiple: true,
      filters: [
        {
          name: 'Documents & Images',
          extensions: ['pdf', 'txt', 'md', 'png', 'jpg', 'jpeg', 'gif', 'webp']
        }
      ]
    })

    if (selected) {
      const files = Array.isArray(selected) ? selected : [selected]
      for (const filePath of files) {
        const name = filePath.split('/').pop() || filePath.split('\\').pop() || 'file'
        const ext = name.split('.').pop()?.toLowerCase() || ''
        const attachment: Attachment = {
          path: filePath,
          name,
          size: 'N/A',
          format: ext
        }
        chatStore.addAttachment(attachment)
      }
    }
  } catch (error) {
    console.error('Failed to open file picker:', error)
  }
}

function formatAttachmentName(name: string): string {
  if (name.length > 20) {
    return name.substring(0, 17) + '...'
  }
  return name
}

function getAttachmentIcon(format: string): string {
  const imageFormats = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp']
  if (imageFormats.includes(format.toLowerCase())) {
    return 'M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z'
  }
  return 'M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z'
}
</script>

<template>
  <div class="flex h-full">
    <!-- Sessions Sidebar -->
    <div class="w-[200px] border-r border-border flex flex-col">
      <div class="p-3 border-b border-border flex items-center justify-between">
        <span class="text-sm font-medium">History</span>
        <button
          class="btn-icon text-accent btn-press"
          @click="chatStore.createSession"
        >
          <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
          </svg>
        </button>
      </div>

      <div class="flex-1 overflow-y-auto p-2 space-y-1">
        <TransitionGroup name="list">
          <button
            v-for="session in chatStore.sessions"
            :key="session.id"
            class="w-full text-left px-3 py-2 rounded-lg text-sm transition-colors"
            :class="session.isActive ? 'bg-bg-tertiary text-text-primary' : 'text-text-secondary hover:bg-bg-tertiary/50'"
            @click="chatStore.selectSession(session.id)"
          >
            <div class="truncate">{{ session.title }}</div>
            <div class="text-xxs text-text-secondary/60 mt-0.5">{{ session.updatedAt }}</div>
          </button>
        </TransitionGroup>

        <div v-if="chatStore.sessions.length === 0" class="text-center text-text-secondary/50 text-sm py-8">
          No conversations yet
        </div>
      </div>
    </div>

    <!-- Chat Area -->
    <div class="flex-1 flex flex-col">
      <!-- Messages -->
      <div class="flex-1 overflow-y-auto p-4 space-y-4">
        <template v-if="chatStore.hasActiveSession">
          <TransitionGroup name="message">
            <div
              v-for="message in chatStore.messages"
              :key="message.id"
              class="max-w-[80%]"
              :class="message.role === 'user' ? 'ml-auto' : ''"
            >
              <div
                class="rounded-lg p-3 selectable"
                :class="message.role === 'user' ? 'bg-accent text-white' : 'bg-bg-secondary'"
              >
                <div class="whitespace-pre-wrap">{{ message.content }}</div>
                <div v-if="message.isStreaming" class="mt-2 flex items-center gap-2">
                  <div class="w-2 h-2 bg-accent rounded-full animate-pulse"></div>
                  <span class="text-xs text-text-secondary">Generating...</span>
                </div>
              </div>
            </div>
          </TransitionGroup>
        </template>

        <div v-else class="flex flex-col items-center justify-center h-full text-text-secondary animate-fadeIn">
          <div class="w-16 h-16 mb-4 rounded-2xl bg-accent/10 flex items-center justify-center">
            <svg class="w-8 h-8 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M8 12h.01M12 12h.01M16 12h.01M21 12c0 4.418-4.03 8-9 8a9.863 9.863 0 01-4.255-.949L3 20l1.395-3.72C3.512 15.042 3 13.574 3 12c0-4.418 4.03-8 9-8s9 3.582 9 8z" />
            </svg>
          </div>
          <h2 class="text-lg font-semibold text-text-primary mb-1">Start a Conversation</h2>
          <p class="text-sm mb-4">Ask questions, get help, or just chat with your AI assistant</p>
          <button class="btn-primary btn-press text-sm" @click="chatStore.createSession">
            New Conversation
          </button>
        </div>
      </div>

      <!-- Input Area -->
      <div class="p-4 border-t border-border">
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
            <button
              class="text-text-secondary hover:text-error transition-colors"
              @click="chatStore.removeAttachment(att.path)"
            >
              <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
              </svg>
            </button>
          </div>
        </div>

        <div class="flex items-center gap-2 mb-2">
          <button
            class="px-2 py-1 text-xs rounded btn-press"
            :class="chatStore.ragEnabled ? 'bg-accent text-white' : 'bg-bg-tertiary text-text-secondary'"
            @click="chatStore.toggleRag"
          >
            Smart Search {{ chatStore.ragEnabled ? 'ON' : 'OFF' }}
          </button>
          <span v-if="chatStore.isGenerating" class="text-xs text-text-secondary flex items-center gap-1.5">
            <span class="w-1.5 h-1.5 bg-accent rounded-full animate-pulse"></span>
            Generating...
          </span>
        </div>

        <div class="flex gap-2">
          <!-- Attachment Button -->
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
          <input
            v-model="chatStore.inputText"
            type="text"
            class="input flex-1"
            placeholder="Type a message..."
            :disabled="!chatStore.hasActiveSession || chatStore.isGenerating"
            @keyup.enter="chatStore.sendMessage"
          />
          <button
            v-if="chatStore.isGenerating"
            class="btn-secondary btn-press"
            @click="chatStore.stopGeneration"
          >
            Stop
          </button>
          <button
            v-else
            class="btn-primary btn-press"
            :disabled="!chatStore.hasActiveSession || !chatStore.inputText.trim()"
            @click="chatStore.sendMessage"
          >
            Send
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
