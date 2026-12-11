import { onBeforeUnmount, ref } from 'vue'

/**
 * Push-to-talk microphone recorder. Captures audio as a single Blob you can
 * ship to the backend for transcription.
 *
 * Usage:
 *   const { isRecording, start, stop, supported } = useRecorder()
 *   await start()
 *   const blob = await stop()
 */
export function useRecorder() {
  const isRecording = ref(false)
  const error = ref<string | null>(null)
  const supported = typeof navigator !== 'undefined' && !!navigator.mediaDevices

  let stream: MediaStream | null = null
  let recorder: MediaRecorder | null = null
  let chunks: Blob[] = []

  async function start(): Promise<void> {
    if (!supported) {
      error.value = 'MediaRecorder API not supported in this environment.'
      throw new Error(error.value)
    }
    if (isRecording.value) return
    error.value = null
    chunks = []
    stream = await navigator.mediaDevices.getUserMedia({ audio: true })
    const mime = pickMime()
    recorder = new MediaRecorder(stream, mime ? { mimeType: mime } : undefined)
    recorder.ondataavailable = (e) => {
      if (e.data && e.data.size > 0) chunks.push(e.data)
    }
    recorder.start()
    isRecording.value = true
  }

  function pickMime(): string | null {
    const candidates = [
      'audio/webm;codecs=opus',
      'audio/ogg;codecs=opus',
      'audio/webm',
      'audio/mp4',
    ]
    for (const m of candidates) {
      if (typeof MediaRecorder !== 'undefined' && MediaRecorder.isTypeSupported(m)) {
        return m
      }
    }
    return null
  }

  async function stop(): Promise<Blob | null> {
    if (!recorder) return null
    const result = new Promise<Blob>((resolve) => {
      recorder!.onstop = () => {
        const blob = new Blob(chunks, {
          type: recorder?.mimeType || 'audio/webm',
        })
        resolve(blob)
      }
    })
    recorder.stop()
    stream?.getTracks().forEach((t) => t.stop())
    stream = null
    recorder = null
    isRecording.value = false
    return await result
  }

  function cancel() {
    if (!recorder) return
    recorder.onstop = null
    try {
      recorder.stop()
    } catch {
      // ignore
    }
    stream?.getTracks().forEach((t) => t.stop())
    stream = null
    recorder = null
    chunks = []
    isRecording.value = false
  }

  onBeforeUnmount(() => {
    cancel()
  })

  return { isRecording, error, supported, start, stop, cancel }
}

/**
 * Decode a MediaRecorder blob (webm/opus, ogg, mp4...) with the Web Audio
 * API and re-encode it as 16 kHz mono 16-bit PCM WAV, the format Whisper
 * wants. The backend's decoder has no Opus support, so raw browser blobs
 * would fail to transcribe.
 */
export async function blobToWav16k(blob: Blob): Promise<Uint8Array> {
  const rate = 16000
  const ctx = new AudioContext()
  let decoded: AudioBuffer
  try {
    decoded = await ctx.decodeAudioData(await blob.arrayBuffer())
  } finally {
    void ctx.close()
  }
  const frames = Math.max(1, Math.ceil(decoded.duration * rate))
  const offline = new OfflineAudioContext(1, frames, rate)
  const src = offline.createBufferSource()
  src.buffer = decoded
  src.connect(offline.destination)
  src.start()
  const pcm = (await offline.startRendering()).getChannelData(0)

  const out = new DataView(new ArrayBuffer(44 + pcm.length * 2))
  const ascii = (off: number, s: string) => [...s].forEach((c, i) => out.setUint8(off + i, c.charCodeAt(0)))
  ascii(0, 'RIFF')
  out.setUint32(4, 36 + pcm.length * 2, true)
  ascii(8, 'WAVE')
  ascii(12, 'fmt ')
  out.setUint32(16, 16, true) // fmt chunk size
  out.setUint16(20, 1, true) // PCM
  out.setUint16(22, 1, true) // mono
  out.setUint32(24, rate, true)
  out.setUint32(28, rate * 2, true) // byte rate
  out.setUint16(32, 2, true) // block align
  out.setUint16(34, 16, true) // bits per sample
  ascii(36, 'data')
  out.setUint32(40, pcm.length * 2, true)
  for (let i = 0; i < pcm.length; i++) {
    const v = Math.max(-1, Math.min(1, pcm[i]))
    out.setInt16(44 + i * 2, v < 0 ? v * 0x8000 : v * 0x7fff, true)
  }
  return new Uint8Array(out.buffer)
}
