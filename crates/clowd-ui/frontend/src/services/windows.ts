import { invoke, isTauri } from '@tauri-apps/api/core'

export const isWindows = isTauri() && navigator.userAgent.includes('Windows NT')

export interface WindowsDesktop {
  version: string
  revision: string | null
  startup: boolean | null
  offload: boolean
}

export function windowsError(error: unknown, fallback: string) {
  return isWindows && error && typeof error === 'object' && 'message' in error
    ? String(error.message) : fallback
}

export async function syncWindowsTheme(theme: string) {
  const accent = await invoke<number[] | null>('windows_theme', {
    dark: theme === 'system' ? null : theme === 'dark',
  })
  if (!accent) return
  // Keep white button text readable even with a pale Windows accent.
  const luminance = (rgb: number[]) => rgb.reduce((sum, c, index) => {
    const channel = c / 255
    const linear = channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4
    return sum + linear * [0.2126, 0.7152, 0.0722][index]
  }, 0)
  const darker = (rgb: number[]) => rgb.map(c => Math.floor(c * 0.9))
  let rgb = accent
  while (luminance(rgb) > 0.183) rgb = darker(rgb)
  const style = document.documentElement.style
  style.setProperty('--c-accent', rgb.join(' '))
  style.setProperty('--c-accent-hover', darker(rgb).join(' '))
}
