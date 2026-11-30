import { createApp } from 'vue'
import { createPinia } from 'pinia'
import ElementPlus from 'element-plus'
import 'element-plus/dist/index.css'
import 'element-plus/theme-chalk/dark/css-vars.css'
import 'cesium/Build/Cesium/Widgets/widgets.css'

import App from './App.vue'
import router from './router'
import './styles/index.scss'

// 纯 HTTP 访问（非安全上下文）时浏览器不提供 crypto.randomUUID，
// 这里用 crypto.getRandomValues 补齐 UUID v4 实现，避免新建对象/示例场景失败。
if (typeof crypto.randomUUID !== 'function') {
  const bytes = new Uint8Array(16)
  Object.defineProperty(crypto, 'randomUUID', {
    configurable: true,
    value: () => {
      crypto.getRandomValues(bytes)
      bytes[6] = (bytes[6] & 0x0f) | 0x40
      bytes[8] = (bytes[8] & 0x3f) | 0x80
      const hex = Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('')
      return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`
    }
  })
}

createApp(App).use(createPinia()).use(router).use(ElementPlus).mount('#app')
