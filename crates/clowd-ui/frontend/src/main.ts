import { createApp } from 'vue'
import { createPinia } from 'pinia'
import router from './router'
import App from './App.vue'
import './assets/styles/main.css'
import { listen } from '@tauri-apps/api/event'

// Debug: Listen for all chat:token events at the app level
listen('chat:token', (event) => {
  console.log('[GLOBAL] Received chat:token event:', event)
}).then(() => {
  console.log('[GLOBAL] Registered chat:token listener')
})

// Handle tray events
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
