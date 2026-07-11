import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'

export interface ToolInfo {
  name: string
  description: string
  parameters: unknown
}

export const useToolsStore = defineStore('tools', () => {
  const tools = ref<ToolInfo[]>([])
  const isLoading = ref(false)
  const error = ref<string | null>(null)

  const count = computed(() => tools.value.length)
  const hasAny = computed(() => tools.value.length > 0)

  async function refresh() {
    isLoading.value = true
    error.value = null
    try {
      tools.value = await invoke<ToolInfo[]>('list_tools')
    } catch (e) {
      error.value = String(e)
      console.error('Failed to load tools:', e)
    } finally {
      isLoading.value = false
    }
  }

  async function testMcpServer(server: {
    name: string
    command: string
    args: string[]
    env: Record<string, string>
  }): Promise<ToolInfo[]> {
    return await invoke<ToolInfo[]>('test_mcp_server', server)
  }

  async function reload() {
    await invoke('reload_tools')
    await refresh()
  }

  return {
    tools,
    isLoading,
    error,
    count,
    hasAny,
    refresh,
    testMcpServer,
    reload,
  }
})
