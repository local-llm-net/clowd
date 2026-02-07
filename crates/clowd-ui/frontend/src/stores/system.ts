import { defineStore } from 'pinia'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { SystemInfo, LiveStats } from '@/types'

export const useSystemStore = defineStore('system', () => {
  // State
  const systemInfo = ref<SystemInfo | null>(null)
  const liveStats = ref<LiveStats>({
    cpuUsage: '0%',
    ramUsage: '0%',
    storageFree: '0 GB',
  })
  const isLoading = ref(false)
  let pollInterval: ReturnType<typeof setInterval> | null = null

  // Actions
  async function loadSystemInfo() {
    isLoading.value = true
    try {
      systemInfo.value = await invoke<SystemInfo>('get_system_info')
    } catch (error) {
      console.error('Failed to load system info:', error)
    } finally {
      isLoading.value = false
    }
  }

  async function fetchLiveStats() {
    try {
      liveStats.value = await invoke<LiveStats>('get_live_stats')
    } catch (error) {
      console.error('Failed to fetch live stats:', error)
    }
  }

  function startStatsPolling(intervalMs = 2000) {
    if (pollInterval) {
      clearInterval(pollInterval)
    }
    // Fetch immediately
    fetchLiveStats()
    // Then poll at interval
    pollInterval = setInterval(fetchLiveStats, intervalMs)
  }

  function stopStatsPolling() {
    if (pollInterval) {
      clearInterval(pollInterval)
      pollInterval = null
    }
  }

  return {
    // State
    systemInfo,
    liveStats,
    isLoading,
    // Actions
    loadSystemInfo,
    fetchLiveStats,
    startStatsPolling,
    stopStatsPolling,
  }
})
