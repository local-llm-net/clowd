import { createRouter, createWebHistory } from 'vue-router'
import { isWindows } from '@/services/windows'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    ...(isWindows ? [{ path: '/desktop', name: 'desktop', component: () => import('@/views/DesktopView.vue') }] : []),
    {
      path: '/',
      // Chat is home; it links to Models when nothing is loaded yet.
      redirect: '/chat',
    },
    {
      path: '/chat',
      name: 'chat',
      component: () => import('@/views/ChatView.vue'),
    },
    {
      path: '/coding',
      name: 'coding',
      component: () => import('@/views/CodingView.vue'),
    },
    {
      path: '/documents',
      name: 'documents',
      component: () => import('@/views/DocumentsView.vue'),
    },
    {
      path: '/models',
      name: 'models',
      component: () => import('@/views/ModelsView.vue'),
    },
    {
      path: '/settings',
      name: 'settings',
      component: () => import('@/views/SettingsView.vue'),
    },
  ],
})

export default router
