import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useToastStore } from '@/stores/toast'

export const speaker = ref<symbol>()
export const paused = ref(false)
let audio: AudioContext | undefined

export function stopSpeech() {
  speaker.value = undefined
  paused.value = false
  void audio?.close()
  audio = undefined
}

export async function pauseSpeech() {
  const player = audio
  if (!player) return
  if (paused.value) await player.resume()
  else await player.suspend()
  if (audio === player) paused.value = player.state === 'suspended'
}

export async function readReply(owner: symbol, body: HTMLElement) {
  stopSpeech()
  const copy = body.cloneNode(true) as HTMLElement
  copy.querySelectorAll('pre, button, svg, script, style').forEach(el => el.remove())
  copy.querySelectorAll('li,p,br,h1,h2,h3,tr').forEach(el => el.after(' '))
  const text = (copy.textContent ?? '').replace(/\s+/g, ' ').trim()
  if (!text) return useToastStore().info('No prose to read. Code blocks are skipped.')
  let player: AudioContext
  try { player = new AudioContext() }
  catch { return useToastStore().error('Audio output is unavailable.') }
  try {
    audio = player
    speaker.value = owner
    await player.resume()
    let remaining = text
    while (remaining && player === audio) {
      let end = Math.min(remaining.length, 760)
      if (end < remaining.length) {
        const sentence = remaining.slice(0,end).search(/[.!?]\s[^.!?]*$/)
        const space = remaining.lastIndexOf(' ', end)
        if (sentence > 300) end = sentence + 1
        else if (space > 0) end = space
        else if (/[\uD800-\uDBFF]/.test(remaining[end - 1])) end--
      }
      const bytes = await invoke<ArrayBuffer>('read_aloud', { text: remaining.slice(0,end) })
      if (player !== audio) return
      remaining = remaining.slice(end).trimStart()
      const buffer = await player.decodeAudioData(bytes)
      if (player !== audio) return
      const source = player.createBufferSource()
      source.buffer = buffer
      source.connect(player.destination)
      await new Promise<void>(resolve => {
        source.onended = () => resolve()
        player.onstatechange = () => { if (player.state === 'closed') resolve() }
        source.start()
      })
    }
  } catch (error) {
    if (audio === player) useToastStore().error(String(error))
  } finally {
    if (audio === player) stopSpeech()
  }
}
