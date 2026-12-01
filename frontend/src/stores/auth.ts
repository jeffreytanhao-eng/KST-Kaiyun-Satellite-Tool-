import { computed, ref } from 'vue'
import { defineStore } from 'pinia'

import { fetchMe, login as loginApi, type UserInfo } from '@/api/auth'
import { getToken, setToken } from '@/api/http'

// 测试阶段跳过登录页：使用以下内置账号自动登录，恢复登录页时删除即可。
const DEFAULT_USERNAME = import.meta.env.VITE_DEFAULT_USERNAME || 'admin'
const DEFAULT_PASSWORD = import.meta.env.VITE_DEFAULT_PASSWORD || ''

export const useAuthStore = defineStore('auth', () => {
  const token = ref<string | null>(getToken())
  const user = ref<UserInfo | null>(null)
  const isAuthenticated = computed(() => Boolean(token.value))

  async function login(username: string, password: string) {
    const result = await loginApi(username, password)
    token.value = result.token
    user.value = result.user
    setToken(result.token)
  }

  /**
   * 确保已登录：有令牌则校验用户信息，无令牌则用内置账号自动登录。
   * 测试阶段由路由守卫直接调用，不跳转登录页。
   */
  async function ensureSession(): Promise<boolean> {
    if (token.value && user.value) return true
    if (token.value) {
      try {
        user.value = await fetchMe()
        return true
      } catch {
        logout()
      }
    }
    if (!DEFAULT_USERNAME || !DEFAULT_PASSWORD) return false
    try {
      await login(DEFAULT_USERNAME, DEFAULT_PASSWORD)
      return true
    } catch {
      return false
    }
  }

  function logout() {
    token.value = null
    user.value = null
    setToken(null)
  }

  return { token, user, isAuthenticated, login, ensureSession, logout }
})
