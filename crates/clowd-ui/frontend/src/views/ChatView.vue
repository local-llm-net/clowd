<script setup lang="ts">
import { onMounted } from 'vue'
import { useChatStore } from '@/stores/chat'

const chatStore = useChatStore()

onMounted(async () => {
  await chatStore.loadSessions()
  await chatStore.setupListeners()
})
</script>

<template>
  <div class="flex h-full">
    <!-- Sessions Sidebar -->
    <div class="w-[200px] border-r border-border flex flex-col">
      <div class="p-3 border-b border-border flex items-center justify-between">
        <span class="text-sm font-medium">History</span>
        <button
          class="btn-icon text-accent"
          @click="chatStore.createSession"
        >
          <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
          </svg>
        </button>
      </div>

      <div class="flex-1 overflow-y-auto p-2 space-y-1">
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
        </template>

        <div v-else class="flex flex-col items-center justify-center h-full text-text-secondary">
          <svg class="w-16 h-16 mb-4 text-text-secondary/30" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M8 12h.01M12 12h.01M16 12h.01M21 12c0 4.418-4.03 8-9 8a9.863 9.863 0 01-4.255-.949L3 20l1.395-3.72C3.512 15.042 3 13.574 3 12c0-4.418 4.03-8 9-8s9 3.582 9 8z" />
          </svg>
          <p>Select a conversation or start a new one</p>
        </div>
      </div>

      <!-- Input Area -->
      <div class="p-4 border-t border-border">
        <div class="flex items-center gap-2 mb-2">
          <button
            class="px-2 py-1 text-xs rounded"
            :class="chatStore.ragEnabled ? 'bg-accent text-white' : 'bg-bg-tertiary text-text-secondary'"
            @click="chatStore.toggleRag"
          >
            RAG {{ chatStore.ragEnabled ? 'ON' : 'OFF' }}
          </button>
          <span v-if="chatStore.isGenerating" class="text-xs text-text-secondary">
            {{ chatStore.totalTokens }} tokens
          </span>
        </div>

        <div class="flex gap-2">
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
            class="btn-secondary"
            @click="chatStore.stopGeneration"
          >
            Stop
          </button>
          <button
            v-else
            class="btn-primary"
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
