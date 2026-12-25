<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { invoke } from '@tauri-apps/api/core'
import { useDocumentsStore } from '@/stores/documents'

interface Preview {
  id: string
  folder: string
  directories: string[]
  files: {name: string; bytes: number}[]
  existing: number
  skipped: number
  limited: boolean
}
const store = useDocumentsStore()
const dialog = ref<HTMLDialogElement>()
const route = useRoute()
const router = useRouter()
onMounted(() => {
  if (route.query.folder === '1') {
    if (!store.isProcessing) dialog.value?.showModal()
    void router.replace('/documents')
  }
})
const preview = ref<Preview>()
const recursive = ref(false)
const busy = ref(false)
const error = ref('')
const selected = ref<number[]>([])
const edit = ref<number>()
const stem = ref('')
const directory = ref(0)
const size = computed(() => selected.value.reduce((sum, i) => sum + (preview.value?.files[i]?.bytes ?? 0), 0))
let disposed = false
function clear() {
  if (preview.value) void invoke('close_folder', { id: preview.value.id })
  preview.value = undefined
  selected.value = []
  edit.value = undefined
  error.value = ''
}
onBeforeUnmount(() => { disposed = true; clear() })
async function choose() {
  busy.value = true
  error.value = ''
  try {
    const result = await invoke<Preview | null>('preview_folder', { recursive: recursive.value })
    if (result && disposed) await invoke('close_folder', { id: result.id })
    else if (result) {
      preview.value = result
      selected.value = result.files.map((_, i) => i)
    }
  } catch (e) { error.value = (e as {message?:string}).message ?? String(e) }
  finally { busy.value = false }
}
function organize(index: number, name: string) {
  edit.value = index
  const split = name.lastIndexOf('\\')
  directory.value = preview.value!.directories.indexOf(name.slice(0, split + 1).replace(/\\$/, ''))
  stem.value = name.slice(split + 1, name.lastIndexOf('.'))
  error.value = ''
}
async function move() {
  const p = preview.value
  const index = edit.value
  if (!p || index === undefined) return
  busy.value = true
  error.value = ''
  try {
    if (await invoke<boolean>('organize_file', { id: p.id, index, directory: directory.value, stem: stem.value })) {
      const file = p.files[index]
      file.name = [p.directories[directory.value], stem.value + file.name.slice(file.name.lastIndexOf('.'))].filter(Boolean).join('\\')
      edit.value = undefined
    }
  } catch (e) { error.value = String(e) }
  finally { busy.value = false }
}
async function suggestName() {
  if (!preview.value || edit.value === undefined) return
  busy.value = true
  error.value = ''
  try {
    const input = preview.value.files[edit.value].name.split('\\').pop()
    stem.value = await invoke<string>('desktop_suggest', { task: 'name', input })
  } catch (e) { error.value = String(e) }
  finally { busy.value = false }
}
function start() {
  const p = preview.value!
  preview.value = undefined
  dialog.value?.close()
  void store.importFolder(p.id, selected.value.map(index => ({index, name:p.files[index].name})))
}
</script>

<template>
  <button class="btn-secondary btn-press" :disabled="store.isProcessing" @click="dialog?.showModal()">Add folder</button>
  <dialog ref="dialog" class="m-auto bg-bg-secondary text-text-primary border border-border rounded-xl w-[620px] max-w-[95vw] p-5 backdrop:bg-black/60"
    @cancel="busy && $event.preventDefault()" @close="clear">
    <div class="space-y-3 text-sm">
      <h2 class="text-lg font-semibold">{{ preview ? 'Review files' : 'Add a folder' }}</h2>
      <p>Clowd saves searchable text locally. Adding files leaves the originals in place. Changes aren’t synced automatically.</p>
      <template v-if="!preview">
        <p class="text-text-secondary">PDF, Word (.docx), text, Markdown, HTML and RTF up to 25 MB each. Hidden, linked and online-only items are skipped.</p>
        <label class="flex gap-2"><input v-model="recursive" type="checkbox" :disabled="busy"> Include subfolders</label>
      </template>
      <template v-else>
        <p class="selectable break-all font-medium">{{ preview.folder }}</p>
        <p>{{ preview.files.length }} available · {{ preview.existing }} already added · {{ preview.skipped }} items skipped</p>
        <p v-if="preview.limited" class="text-warning">Only part of this folder was reviewed. Choose a smaller folder to see more.</p>
        <template v-if="edit !== undefined">
          <p class="break-all">Change original: {{ preview.files[edit].name }}</p>
          <label class="block">File name (extension stays the same)<input v-model="stem" :disabled="busy" class="input w-full"></label>
          <button class="btn-secondary" :disabled="busy" @click="suggestName">Suggest a name locally</button>
          <label class="block">Move to<select v-model="directory" :disabled="busy" class="input w-full">
            <option v-for="(dir,i) in preview.directories" :key="dir" :value="i">{{ dir || 'Chosen folder' }}</option>
          </select></label>
          <p class="text-xs">Only existing folders in this review are available. Canceling the import won’t undo approved changes.</p>
        </template>
        <template v-else-if="preview.files.length">
          <label class="flex gap-2"><input type="checkbox" :checked="selected.length === preview.files.length"
            @change="selected = selected.length === preview.files.length ? [] : preview.files.map((_,i) => i)"> Select all · {{ (size / 1048576).toFixed(1) }} MB selected</label>
          <div class="max-h-[34vh] overflow-auto divide-y divide-border">
            <div v-for="(file,i) in preview.files" :key="i" class="flex items-center gap-2 py-2">
              <label class="flex flex-1 gap-2 break-all"><input v-model="selected" type="checkbox" :value="i">{{ file.name }}</label>
              <button class="btn-ghost text-xs" @click="organize(i,file.name)">Move or rename</button>
            </div>
          </div>
        </template>
        <p v-else>No new documents found. Try another folder or include subfolders.</p>
      </template>
      <p v-if="error" role="alert" class="text-error">{{ error }}</p>
      <div class="flex justify-end gap-2">
        <button :disabled="busy" class="btn-secondary" @click="dialog?.close()">Cancel</button>
        <button v-if="!preview" :disabled="busy" class="btn-primary" @click="choose">{{ busy ? 'Reviewing…' : 'Choose folder…' }}</button>
        <template v-else-if="edit !== undefined">
          <button :disabled="busy" class="btn-secondary" @click="edit = undefined; error = ''">Back</button>
          <button :disabled="busy || !stem.trim()" class="btn-primary" @click="move">Review change…</button>
        </template>
        <template v-else>
          <button class="btn-secondary" @click="clear">Change folder</button>
          <button class="btn-primary" :disabled="!selected.length" @click="start">Add {{ selected.length }} to search</button>
        </template>
      </div>
    </div>
  </dialog>
</template>
