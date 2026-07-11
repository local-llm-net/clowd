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
