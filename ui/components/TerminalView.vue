<template>
  <div ref="wrap" class="term-wrap-inner"></div>
</template>

<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import { invoke } from '@tauri-apps/api/core'
import { onTermClose, onTermData } from '../lib/store'

const props = defineProps<{ sessionId: string; active: boolean }>()

const wrap = ref<HTMLElement>()
let term: Terminal | null = null
let fit: FitAddon | null = null
let ro: ResizeObserver | null = null
let unData: (() => void) | null = null
let unClose: (() => void) | null = null
let lastCols = 0
let lastRows = 0

function toBytes(b64: string): Uint8Array {
  const bin = atob(b64)
  const arr = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i++) arr[i] = bin.charCodeAt(i)
  return arr
}

function b64encode(text: string): string {
  const bytes = new TextEncoder().encode(text)
  let bin = ''
  for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i])
  return btoa(bin)
}

function doFit() {
  if (!term || !fit || !wrap.value) return
  const w = wrap.value.clientWidth
  const h = wrap.value.clientHeight
  if (w < 20 || h < 20) return
  try {
    fit.fit()
  } catch {
    /* 忽略
-fit 期间尺寸抖动 */
  }
  const cols = term.cols
  const rows = term.rows
  if (cols !== lastCols || rows !== lastRows) {
    lastCols = cols
    lastRows = rows
    invoke('ssh_resize', { id: props.sessionId, cols, rows }).catch(() => {})
  }
}

onMounted(() => {
  term = new Terminal({
    fontFamily: "'Cascadia Mono', 'Consolas', 'JetBrains Mono', monospace",
    fontSize: 13,
    lineHeight: 1.25,
    cursorBlink: true,
    cursorStyle: 'bar',
    scrollback: 8000,
    allowProposedApi: true,
    theme: {
      background: '#0f1115',
      foreground: '#d5dbe6',
      cursor: '#60a5fa',
      cursorAccent: '#0f1115',
      selectionBackground: 'rgba(96,165,250,0.32)',
      black: '#1b1f27',
      red: '#f87171',
      green: '#4ade80',
      yellow: '#fbbf24',
      blue: '#60a5fa',
      magenta: '#c084fc',
      cyan: '#22d3ee',
      white: '#d5dbe6',
      brightBlack: '#5b6675',
      brightRed: '#fca5a5',
      brightGreen: '#86efac',
      brightYellow: '#fde68a',
      brightBlue: '#93c5fd',
      brightMagenta: '#d8b4fe',
      brightCyan: '#67e8f9',
      brightWhite: '#f8fafc',
    },
  })
  fit = new FitAddon()
  term.loadAddon(fit)
  if (wrap.value) {
    term.open(wrap.value)
    requestAnimationFrame(() => doFit())
  }

  term.onData((data) => {
    invoke('ssh_input', { id: props.sessionId, data: b64encode(data) }).catch(() => {})
  })

  unData = onTermData(props.sessionId, (b64) => {
    term?.write(toBytes(b64))
  })
  unClose = onTermClose(props.sessionId, () => {
    term?.writeln('\r\n\x1b[33m[连接已断开]\x1b[0m')
  })

  ro = new ResizeObserver(() => doFit())
  if (wrap.value) ro.observe(wrap.value)
})

watch(
  () => props.active,
  (v) => {
    if (v) {
      requestAnimationFrame(() => {
        doFit()
        term?.focus()
      })
    }
  },
)

onBeforeUnmount(() => {
  unData?.()
  unClose?.()
  ro?.disconnect()
  term?.dispose()
  term = null
})
</script>

<style scoped>
.term-wrap-inner {
  width: 100%;
  height: 100%;
}
</style>