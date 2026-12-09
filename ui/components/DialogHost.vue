<template>
  <div v-if="dlg.current" class="mask" @mousedown.self="cancel">
    <div class="modal" style="width: 420px">
      <div class="modal-head">
        <span class="modal-title">{{ dlg.current.title }}</span>
      </div>
      <div class="modal-body">
        <div v-if="dlg.current.label" style="font-size: 12.5px; color: var(--text-2); line-height: 1.7; margin-bottom: 10px">
          {{ dlg.current.label }}
        </div>
        <input
          v-if="dlg.current.kind === 'text'"
          ref="inputEl"
          v-model="dlg.current.value"
          class="dlg-input"
          @keydown.enter="ok"
        />
      </div>
      <div class="modal-foot">
        <button class="btn" @click="cancel">取消</button>
        <button class="btn" :class="dlg.current.label === 'danger' ? 'danger' : 'primary'" @click="ok">
          确定
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'
import { dlg } from '../lib/dialog'

const inputEl = ref<HTMLInputElement>()

watch(
  () => dlg.current,
  async (v) => {
    if (v?.kind === 'text') {
      await nextTick()
      inputEl.value?.focus()
      inputEl.value?.select()
    }
  },
)

function ok() {
  const cur = dlg.current
  if (!cur) return
  dlg.current = null
  cur.resolve(cur.kind === 'text' ? cur.value : true)
}

function cancel() {
  const cur = dlg.current
  if (!cur) return
  dlg.current = null
  cur.resolve(cur.kind === 'text' ? null : false)
}
</script>

<style scoped>
.dlg-input {
  width: 100%;
  height: 32px;
  padding: 0 10px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius);
  outline: none;
}
.dlg-input:focus {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px rgba(59, 130, 246, 0.1);
}
</style>