import { defineStore } from 'pinia'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { DocumentInfo, ChunkInfo, SearchResult, ProcessingProgress } from '@/types'
import { useAppStore } from './app'
import { useToastStore } from './toast'
import { notify } from '@/services/notifications'
import { isWindows } from '@/services/windows'

export const useDocumentsStore = defineStore('documents', () => {
  const appStore = useAppStore()

  // State
  const documents = ref<DocumentInfo[]>([])
  const searchQuery = ref('')
  const searchResults = ref<SearchResult[]>([])
  const isSearching = ref(false)
  const isProcessing = ref(false)
  const batch = ref('')
  const stopping = ref(false)
  const summary = ref('')
  const failures = ref<string[]>([])
  let listening = false

  async function importFolder(id: string, files: { index: number; name: string }[]) {
    if (isProcessing.value || !files.length) return
    isProcessing.value = true
    stopping.value = false
    failures.value = []
    summary.value = ''
    let added = 0
    try {
      for (const [i, file] of files.entries()) {
        if (stopping.value) break
        batch.value = `${i + 1} of ${files.length} · ${file.name}`
        processingProgress.value = null
        try {
          await invoke('import_folder_file', { id, index: file.index })
          added++
        } catch (error) {
          const reason = (error as { message?: string })?.message ?? 'Could not import'
          failures.value.push(`${file.name}: ${reason}`)
        }
      }
    } finally {
      summary.value = `${added} added · ${failures.value.length} failed · ${files.length - added - failures.value.length} left out`
      void invoke('close_folder', { id })
      batch.value = ''
      isProcessing.value = false
      processingProgress.value = null
      await loadDocuments()
      useToastStore().info(summary.value)
    }
  }
  const processingProgress = ref<ProcessingProgress | null>(null)
  const selectedDocumentId = ref<string | null>(null)
  const selectedDocumentChunks = ref<ChunkInfo[]>([])
  const showDetailView = ref(false)
  const isLoading = ref(false)
  const ocrStatus = ref('checking...')
  const embeddingStatus = ref('not loaded')

  // Actions
  async function loadDocuments() {
    isLoading.value = true
    try {
      documents.value = await invoke<DocumentInfo[]>('list_documents')
    } catch (error) {
      console.error('Failed to load documents:', error)
    } finally {
      isLoading.value = false
    }
  }

  async function addDocument(filePath: string) {
    const toastStore = useToastStore()
    isProcessing.value = true
    processingProgress.value = {
      docId: '',
      stage: 'parsing',
      chunksProcessed: 0,
      totalChunks: null,
    }
    appStore.setStatus('Processing document...')

    try {
      const docId = await invoke<string>('process_document', { filePath })
      // Refresh document list
      await loadDocuments()
      appStore.setStatus('Ready')
      const fileName = filePath.split('/').pop() || filePath.split('\\').pop() || 'Document'
      toastStore.success(`${fileName} processed successfully`)
      notify('Document Ready', `${fileName} is ready for search`)
      return docId
    } catch (error) {
      console.error('Failed to process document:', error)
      appStore.setStatus('Failed to process document')
      toastStore.error('Failed to process document')
      throw error
    } finally {
      isProcessing.value = false
      processingProgress.value = null
    }
  }

  async function deleteDocument(id: string) {
    const toastStore = useToastStore()
    try {
      const doc = documents.value.find(d => d.id === id)
      await invoke('delete_document', { docId: id })
      documents.value = documents.value.filter((d) => d.id !== id)
      if (selectedDocumentId.value === id) {
        backToList()
      }
      toastStore.info(`${doc?.title || 'Document'} deleted`)
    } catch (error) {
      console.error('Failed to delete document:', error)
      const toastStore = useToastStore()
      toastStore.error('Failed to delete document')
      throw error
    }
  }

  async function search() {
    if (!searchQuery.value.trim()) {
      searchResults.value = []
      return
    }

    isSearching.value = true
    try {
      searchResults.value = await invoke<SearchResult[]>('search_documents', {
        query: searchQuery.value,
        limit: 20,
      })
    } catch (error) {
      console.error('Failed to search documents:', error)
    } finally {
      isSearching.value = false
    }
  }

  function clearSearch() {
    searchQuery.value = ''
    searchResults.value = []
  }

  async function viewDocument(id: string) {
    try {
      selectedDocumentChunks.value = await invoke<ChunkInfo[]>('get_document_chunks', {
        docId: id,
      })
      selectedDocumentId.value = id
      showDetailView.value = true
    } catch (error) {
      console.error('Failed to get document chunks:', error)
      throw error
    }
  }

  function backToList() {
    showDetailView.value = false
    selectedDocumentId.value = null
    selectedDocumentChunks.value = []
  }

  function updateProcessingProgress(progress: ProcessingProgress) {
    processingProgress.value = progress

    // Update document status if in list
    const doc = documents.value.find((d) => d.id === progress.docId)
    if (doc) {
      doc.status = 'processing'
    }
  }

  // Setup event listeners
  async function setupListeners() {
    if (isWindows && listening) return
    listening = true
    await listen<ProcessingProgress>('doc:progress', (event) => {
      updateProcessingProgress(event.payload)
    })

    await listen<{ docId: string; chunkCount: number }>('doc:complete', async (_event) => {
      if (batch.value) return
      isProcessing.value = false
      processingProgress.value = null
      // Refresh documents to get updated status
      await loadDocuments()
    })
  }

  return {
    // State
    documents,
    importFolder, batch, stopping, summary, failures,
    searchQuery,
    searchResults,
    isSearching,
    isProcessing,
    processingProgress,
    selectedDocumentId,
    selectedDocumentChunks,
    showDetailView,
    isLoading,
    ocrStatus,
    embeddingStatus,
    // Actions
    loadDocuments,
    addDocument,
    deleteDocument,
    search,
    clearSearch,
    viewDocument,
    backToList,
    updateProcessingProgress,
    setupListeners,
  }
})
