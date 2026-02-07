<script setup lang="ts">
import { onMounted } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { useDocumentsStore } from '@/stores/documents'

const documentsStore = useDocumentsStore()

onMounted(async () => {
  await documentsStore.loadDocuments()
  documentsStore.setupListeners()
})

async function handleAddDocument() {
  const selected = await open({
    multiple: false,
    filters: [{
      name: 'Documents',
      extensions: ['pdf', 'txt', 'md', 'docx', 'doc', 'html', 'htm'],
    }],
  })

  if (selected) {
    await documentsStore.addDocument(selected as string)
  }
}

function getStatusClass(status: string) {
  switch (status) {
    case 'ready': return 'text-success'
    case 'processing': return 'text-warning'
    case 'error': return 'text-error'
    default: return 'text-text-secondary'
  }
}
</script>

<template>
  <div class="h-full flex flex-col p-4">
    <!-- Header -->
    <div class="flex items-center justify-between mb-4">
      <h1 class="text-xl font-semibold">Documents</h1>
      <button class="btn-primary" @click="handleAddDocument">
        Add Document
      </button>
    </div>

    <!-- Search -->
    <div class="flex gap-2 mb-4">
      <input
        v-model="documentsStore.searchQuery"
        type="text"
        class="input flex-1"
        placeholder="Search documents..."
        @keyup.enter="documentsStore.search"
      />
      <button
        class="btn-secondary"
        :disabled="documentsStore.isSearching"
        @click="documentsStore.search"
      >
        Search
      </button>
      <button
        v-if="documentsStore.searchResults.length > 0"
        class="btn-ghost"
        @click="documentsStore.clearSearch"
      >
        Clear
      </button>
    </div>

    <!-- Processing Progress -->
    <div v-if="documentsStore.isProcessing && documentsStore.processingProgress" class="mb-4 card p-4">
      <div class="flex items-center gap-3">
        <div class="w-4 h-4 border-2 border-accent border-t-transparent rounded-full animate-spin"></div>
        <div>
          <div class="text-sm font-medium">Processing document...</div>
          <div class="text-xs text-text-secondary">
            Stage: {{ documentsStore.processingProgress.stage }}
            <span v-if="documentsStore.processingProgress.totalChunks">
              ({{ documentsStore.processingProgress.chunksProcessed }}/{{ documentsStore.processingProgress.totalChunks }} chunks)
            </span>
          </div>
        </div>
      </div>
    </div>

    <!-- Search Results -->
    <div v-if="documentsStore.searchResults.length > 0" class="mb-4">
      <h2 class="text-sm font-medium mb-2 text-text-secondary">
        Search Results ({{ documentsStore.searchResults.length }})
      </h2>
      <div class="space-y-2 max-h-[300px] overflow-y-auto">
        <div
          v-for="result in documentsStore.searchResults"
          :key="`${result.documentId}-${result.chunkText.slice(0, 20)}`"
          class="card p-3"
        >
          <div class="flex items-center gap-2 mb-1">
            <span class="text-sm font-medium">{{ result.documentTitle }}</span>
            <span class="text-xs px-2 py-0.5 rounded bg-bg-tertiary text-text-secondary">
              {{ result.matchType }}
            </span>
            <span class="text-xs text-text-secondary">
              {{ (result.score * 100).toFixed(1) }}%
            </span>
          </div>
          <p class="text-sm text-text-secondary truncate-2 selectable">{{ result.chunkText }}</p>
        </div>
      </div>
    </div>

    <!-- Document List -->
    <div class="flex-1 overflow-y-auto">
      <div v-if="documentsStore.showDetailView" class="space-y-4">
        <!-- Detail View -->
        <button class="btn-ghost flex items-center gap-2" @click="documentsStore.backToList">
          <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 19l-7-7 7-7" />
          </svg>
          Back to list
        </button>

        <div class="grid gap-2">
          <div
            v-for="(chunk, index) in documentsStore.selectedDocumentChunks"
            :key="chunk.id"
            class="card p-3"
          >
            <div class="text-xs text-text-secondary mb-1">Chunk {{ index + 1 }}</div>
            <p class="text-sm selectable">{{ chunk.text }}</p>
          </div>
        </div>
      </div>

      <div v-else class="grid gap-3">
        <div
          v-for="doc in documentsStore.documents"
          :key="doc.id"
          class="card p-4 flex items-center justify-between"
        >
          <div class="flex-1 min-w-0">
            <div class="flex items-center gap-2">
              <span class="font-medium truncate">{{ doc.title }}</span>
              <span class="text-xs px-2 py-0.5 rounded bg-bg-tertiary text-text-secondary">
                {{ doc.format }}
              </span>
            </div>
            <div class="text-xs text-text-secondary mt-1 flex items-center gap-3">
              <span :class="getStatusClass(doc.status)">{{ doc.status }}</span>
              <span>{{ doc.chunks }} chunks</span>
              <span>{{ doc.addedAt }}</span>
            </div>
          </div>
          <div class="flex items-center gap-2">
            <button
              class="btn-ghost text-sm"
              @click="documentsStore.viewDocument(doc.id)"
            >
              View
            </button>
            <button
              class="btn-ghost text-sm text-error"
              @click="documentsStore.deleteDocument(doc.id)"
            >
              Delete
            </button>
          </div>
        </div>

        <div v-if="documentsStore.documents.length === 0 && !documentsStore.isLoading" class="text-center py-12 text-text-secondary">
          <svg class="w-16 h-16 mx-auto mb-4 text-text-secondary/30" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" />
          </svg>
          <p>No documents yet</p>
          <p class="text-sm mt-1">Add documents to enable RAG search</p>
        </div>
      </div>
    </div>
  </div>
</template>
