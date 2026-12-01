import { createRouter, createWebHistory } from 'vue-router'

import { useAuthStore } from '@/stores/auth'

const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes: [
    { path: '/', redirect: '/situation' },
    // 测试阶段跳过登录页：以下登录路由已注释，恢复登录时取消注释即可。
    // {
    //   path: '/login',
    //   name: 'login',
    //   component: () => import('@/views/LoginView.vue'),
    //   meta: { public: true }
    // },
    { path: '/login', redirect: '/situation' },
    {
      path: '/situation',
      name: 'situation',
      component: () => import('@/views/SituationView.vue')
    }
  ]
})

router.beforeEach(async () => {
  const auth = useAuthStore()
  if (!auth.isAuthenticated || !auth.user) {
    await auth.ensureSession()
  }
  return true
})

export default router
