import { createApp } from 'vue'
import { createPinia } from 'pinia'
import router from './router'
import App from './App.vue'
import './assets/styles/main.css'
import './styles/markdown.css'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { isWindows } from './services/windows'

if (isWindows && getCurrentWindow().label === 'reader') {
  void import('./views/ReaderView.vue').then(({ default: Reader }) => createApp(Reader).mount('#app'))
} else {
  // Only the main window should handle tray events and track chat sessions.
  listen('tray:new-conversation', async () => {
    const { useChatStore } = await import('./stores/chat')
    const chatStore = useChatStore()
    router.push('/chat')
    chatStore.createSession()
  })
  const app = createApp(App)
  app.use(createPinia())
  app.use(router)
  app.mount('#app')
}
