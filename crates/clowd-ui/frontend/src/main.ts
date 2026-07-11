import { createApp } from 'vue'
import { createPinia } from 'pinia'
import router from './router'
import App from './App.vue'
import './assets/styles/main.css'
import './styles/markdown.css'
import { listen } from '@tauri-apps/api/event'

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
