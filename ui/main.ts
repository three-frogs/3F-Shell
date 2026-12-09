import { createApp } from 'vue'
import App from './App.vue'
import './styles.css'
import '@xterm/xterm/css/xterm.css'

// 浏览器内预览 UI 时启用假后端（生产构建会被摇树移除）
if (import.meta.env.DEV) {
  const { installMock } = await import('./lib/mock')
  installMock()
}

createApp(App).mount('#app')