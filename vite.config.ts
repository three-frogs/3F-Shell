import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

export default defineConfig({
  root: 'ui',
  plugins: [vue()],
  clearScreen: false,
  server: { port: 5183, strictPort: true },
  envPrefix: ['VITE_', 'TAURI_'],
  build: {
    outDir: '../dist-ui',
    emptyOutDir: true,
    target: 'chrome110',
    minify: 'esbuild',
    sourcemap: false,
  },
})