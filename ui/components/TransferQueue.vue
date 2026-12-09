<template>
  <div class="queue">
    <div class="queue-head">
      <Icon name="list" :size="14" style="color: #64748b" />
      <span>传输队列</span>
      <span class="q-count">{{ state.transfers.length }}</span>
      <div class="q-acts">
        <button
          class="icon-btn"
          title="清除已结束任务"
          :disabled="!hasFinished"
          @click="clearFinished"
        >
          <Icon name="trash" :size="13" />
        </button>
      </div>
    </div>
    <div class="queue-body">
      <div v-if="state.transfers.length === 0" class="q-empty">
        暂无传输记录
        <br />
        <span style="font-size: 11px">上传或下载文件后将在此显示进度</span>
      </div>
      <div v-for="t in ordered" :key="t.id" class="q-item">
        <div class="q-line1">
          <span class="q-dirico" :class="t.dir">
            <Icon :name="t.dir === 'up' ? 'upload' : 'download'" :size="11" />
          </span>
          <span class="q-name" :title="t.remote + ' → ' + t.local">{{ t.name }}</span>
          <span v-if="t.status === 'running'" class="q-pct">{{ pct(t) }}%</span>
          <span v-else class="q-status" :class="t.status" :title="t.error || t.status">
            <Icon
              :name="
                t.status === 'done'
                  ? 'check'
                  : t.status === 'error'
                    ? 'alert'
                    : t.status === 'canceled'
                      ? 'x'
                      : 'clock'
              "
              :size="13"
              :stroke="2.2"
            />
          </span>
          <button
            v-if="t.status === 'running' || t.status === 'pending'"
            class="icon-btn q-cancel"
            title="取消传输"
            @click="cancel(t)"
          >
            <Icon name="close" :size="11" />
          </button>
        </div>
        <div class="q-line2">
          <div class="q-bar" :class="t.status">
            <i :style="{ width: barWidth(t) }"></i>
          </div>
          <span class="q-meta">{{ metaText(t) }}</span>
        </div>
      </div>
    </div>
    <div class="queue-foot">
      <span>共 {{ state.transfers.length }} 条</span>
      <span class="hint">完成后自动停留 10 秒</span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { fmtSize, fmtSpeed, state, type TransferTask } from '../lib/store'
import Icon from './Icon.vue'

const emit = defineEmits<{ (e: 'notify', msg: string, kind?: string): void }>()

const ordered = computed(() =>
  [...state.transfers].sort((a, b) => {
    const rank = (s: string) => (s === 'running' ? 0 : s === 'pending' ? 1 : 2)
    return rank(a.status) - rank(b.status) || b.started - a.started
  }),
)
const hasFinished = computed(() => state.transfers.some((t) => t.status !== 'running' && t.status !== 'pending'))

function pct(t: TransferTask) {
  if (!t.total) return 0
  return Math.min(100, Math.round((t.done / t.total) * 100))
}

function barWidth(t: TransferTask) {
  if (t.status === 'done') return '100%'
  if (t.status === 'error' || t.status === 'canceled') return '100%'
  if (t.status === 'pending') return '0%'
  return `${pct(t)}%`
}

function metaText(t: TransferTask) {
  if (t.status === 'running') {
    return `${fmtSize(t.done)} / ${fmtSize(t.total)} ${fmtSpeed(t.speed)}`
  }
  if (t.status === 'done') return `${fmtSize(t.done)} 已完成`
  if (t.status === 'pending') return '等待中'
  if (t.status === 'canceled') return '已取消'
  return t.error ? t.error.slice(0, 26) : '失败'
}

async function clearFinished() {
  state.transfers = await invoke<TransferTask[]>('transfer_clear_finished')
}

async function cancel(t: TransferTask) {
  try {
    await invoke('transfer_cancel', { taskId: t.id })
  } catch (e: any) {
    emit('notify', String(e), 'error')
  }
}
</script>