<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { useDocumentsStore } from '@/stores/documents'
import ConfirmDialog from '@/components/ui/ConfirmDialog.vue'

const documentsStore = useDocumentsStore()

const confirmDeleteOpen = ref(false)
const pendingDeleteId = ref<string | null>(null)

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

function getFriendlyStage(stage: string): string {
  switch (stage) {
    case 'parsing': return 'Reading document...'
    case 'chunking': return 'Breaking into sections...'
    case 'embedding': return 'Preparing for search...'
    case 'indexing': return 'Building search index...'
    default: return 'Processing...'
  }
}

function requestDelete(id: string) {
  pendingDeleteId.value = id
  confirmDeleteOpen.value = true
}

async function confirmDelete() {
  if (pendingDeleteId.value) {
    await documentsStore.deleteDocument(pendingDeleteId.value)
  }
  confirmDeleteOpen.value = false
  pendingDeleteId.value = null
}

function cancelDelete() {
  confirmDeleteOpen.value = false
  pendingDeleteId.value = null
}
</script>

<template>
  <div class="h-full flex flex-col p-4">
    <!-- Header -->
    <div class="flex items-center justify-between mb-4">
      <h1 class="text-xl font-semibold">Documents</h1>
      <button class="btn-primary btn-press" @click="handleAddDocument">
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
        class="btn-secondary btn-press"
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
    <Transition name="slide-fade">
      <div v-if="documentsStore.isProcessing && documentsStore.processingProgress" class="mb-4 card p-4">
        <div class="flex items-center gap-3">
          <div class="w-4 h-4 border-2 border-accent border-t-transparent rounded-full animate-spin"></div>
          <div>
            <div class="text-sm font-medium">Processing document...</div>
            <div class="text-xs text-text-secondary">
              {{ getFriendlyStage(documentsStore.processingProgress.stage) }}
              <span v-if="documentsStore.processingProgress.totalChunks">
                ({{ documentsStore.processingProgress.chunksProcessed }}/{{ documentsStore.processingProgress.totalChunks }} sections)
              </span>
            </div>
          </div>
        </div>
      </div>
    </Transition>

    <!-- Search Results -->
    <div v-if="documentsStore.searchResults.length > 0" class="mb-4">
      <h2 class="text-sm font-medium mb-2 text-text-secondary">
        Search Results ({{ documentsStore.searchResults.length }})
      </h2>
      <div class="space-y-2 max-h-[300px] overflow-y-auto">
        <div
          v-for="result in documentsStore.searchResults"
          :key="`${result.documentId}-${result.chunkText.slice(0, 20)}`"
          class="card card-hover p-3"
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
        <button class="btn-ghost flex items-center gap-2 btn-press" @click="documentsStore.backToList">
          <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 19l-7-7 7-7" />
          </svg>
          Back to list
        </button>

        <TransitionGroup name="list" tag="div" class="grid gap-2">
          <div
            v-for="(chunk, index) in documentsStore.selectedDocumentChunks"
            :key="chunk.id"
            class="card p-3"
          >
            <div class="text-xs text-text-secondary mb-1">Section {{ index + 1 }}</div>
            <p class="text-sm selectable">{{ chunk.text }}</p>
          </div>
        </TransitionGroup>
      </div>

      <div v-else>
        <TransitionGroup name="list" tag="div" class="grid gap-3">
          <div
            v-for="doc in documentsStore.documents"
            :key="doc.id"
            class="card card-hover p-4 flex items-center justify-between"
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
                <span>{{ doc.chunks }} sections</span>
                <span>{{ doc.addedAt }}</span>
              </div>
            </div>
            <div class="flex items-center gap-2">
              <button
                class="btn-ghost text-sm btn-press"
                @click="documentsStore.viewDocument(doc.id)"
              >
                View
              </button>
              <button
                class="btn-ghost text-sm text-error btn-press"
                @click="requestDelete(doc.id)"
              >
                Delete
              </button>
            </div>
          </div>
        </TransitionGroup>

        <div v-if="documentsStore.documents.length === 0 && !documentsStore.isLoading" class="text-center py-12 text-text-secondary animate-fadeIn">
          <div class="w-16 h-16 mx-auto mb-4 rounded-2xl bg-accent/10 flex items-center justify-center">
            <svg class="w-8 h-8 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" />
            </svg>
          </div>
          <h2 class="text-lg font-semibold text-text-primary mb-1">No Documents Yet</h2>
          <p class="text-sm mb-4">Upload documents to search through them with AI</p>
          <button class="btn-primary btn-press text-sm" @click="handleAddDocument">
            Add Your First Document
          </button>
        </div>
      </div>
    </div>

    <!-- Confirm Delete Dialog -->
    <ConfirmDialog
      :open="confirmDeleteOpen"
      title="Delete Document"
      message="Are you sure you want to delete this document? This will remove it and all its indexed data. This action cannot be undone."
      confirm-label="Delete"
      :danger="true"
      @confirm="confirmDelete"
      @cancel="cancelDelete"
    />
  </div>
</template>
