<template>
  <div class="files">
    <div class="files-toolbar">
      <button class="tb-btn" title="刷新" @click="load(path)">
        <Icon name="refresh" />
      </button>
      <button class="tb-btn" title="上级目录" :disabled="path === '/'" @click="goUp">
        <Icon name="arrow-up" />
      </button>
      <button class="tb-btn" title="新建目录" @click="promptMkdir">
        <Icon name="folder-plus" />
      </button>
      <button class="tb-btn" title="重命名" :disabled="!selected" @click="promptRename">
        <Icon name="edit" />
      </button>
      <button class="tb-btn" title="删除" :disabled="!selected" @click="confirmDelete">
        <Icon name="trash" />
      </button>
      <div class="tb-sep"></div>
      <div class="path-box">
        <Icon name="folder" :size="13" style="color: #f0b429" />
        <input
          v-model="pathInput"
          spellcheck="false"
          @keydown.enter="load(pathInput)"
          @blur="pathInput = path"
        />
      </div>
      <div class="tb-sep"></div>
      <button class="tb-btn primary" title="上传文件到当前目录" @click="doUpload">
        <Icon name="upload" />
        <span>上传</span>
      </button>
      <button class="tb-btn" title="下载所选到本地" :disabled="!selected" @click="doDownload">
        <Icon name="download" />
        <span>下载</span>
      </button>
      <button
        class="tb-btn"
        :title="showQueue ? '隐藏传输列表' : '显示传输列表'"
        @click="emit('toggle-queue')"
      >
        <Icon name="list" />
        <span>传输列表</span>
        <span v-if="activeCount" class="badge">{{ activeCount }}</span>
      </button>
    </div>

    <div class="files-body">
      <div class="file-list" @keydown="onKey">
        <div class="f-head">
          <div>名称</div>
          <div>大小</div>
          <div>修改时间</div>
          <div>权限</div>
        </div>
        <div
          v-for="e in entries"
          :key="e.path"
          class="f-row"
          :class="{ selected: selected?.path === e.path }"
          @click="selected = e"
          @dblclick="openEntry(e)"
        >
          <div class="name">
            <span class="f-ico" :class="e.is_dir ? 'dir' : e.is_symlink ? 'link' : 'file'">
              <Icon :name="e.is_dir ? 'folder' : e.is_symlink ? 'link' : 'file'" :size="15" />
            </span>
            <span :title="e.name">{{ e.name }}</span>
          </div>
          <div class="dim">{{ e.is_dir ? '—' : fmtSize(e.size) }}</div>
          <div class="dim">{{ e.mtime || '—' }}</div>
          <div class="dim mono">{{ e.perms || '—' }}</div>
        </div>
        <div v-if="!loading && entries.length === 0" class="files-empty">目录为空</div>
        <div v-if="loading" class="files-empty">读取中…</div>
      </div>
      <div v-if="showQueue" class="files-divider"></div>
      <slot name="aside"></slot>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { fmtSize, state } from '../lib/store'
import { askConfirm, askText } from '../lib/dialog'
import Icon from './Icon.vue'

const props = defineProps<{ sessionId: string; showQueue: boolean }>()
const emit = defineEmits<{ (e: 'toggle-queue'): void; (e: 'notify', msg: string, kind?: string): void }>()

interface Entry {
  name: string
  path: string
  is_dir: boolean
  is_symlink: boolean
  size: number | null
  perms: string | null
  mtime: string | null
}

const path = ref('/')
const pathInput = ref('/')
const entries = ref<Entry[]>([])
const selected = ref<Entry | null>(null)
const loading = ref(false)
const activeCount = computed(
  () => state.transfers.filter((t) => t.status === 'running' || t.status === 'pending').length,
)

async function load(target: string) {
  loading.value = true
  try {
    const res = await invoke<{ path: string; entries: Entry[] }>('dir_list', {
      id: props.sessionId,
      path: target || '/',
    })
    path.value = res.path
    pathInput.value = res.path
    entries.value = res.entries
    selected.value = null
  } catch (e: any) {
    emit('notify', String(e), 'error')
  } finally {
    loading.value = false
  }
}

function goUp() {
  if (path.value === '/') return
  const idx = path.value.lastIndexOf('/')
  load(idx <= 0 ? '/' : path.value.slice(0, idx))
}

function openEntry(e: Entry) {
  if (e.is_dir) {
    load(e.path)
  } else {
    invoke('open_remote', { id: props.sessionId, path: e.path }).catch((err) =>
      emit('notify', String(err), 'error'),
    )
  }
}

async function promptMkdir() {
  const name = await askText('新建目录', `在当前目录 ${path.value} 下创建`)
  if (!name) return
  const target = path.value === '/' ? `/${name}` : `${path.value}/${name}`
  try {
    await invoke('fs_mkdir', { id: props.sessionId, path: target })
    emit('notify', '目录已创建')
    load(path.value)
  } catch (e: any) {
    emit('notify', String(e), 'error')
  }
}

async function promptRename() {
  if (!selected.value) return
  const name = await askText('重命名', selected.value.path, selected.value.name)
  if (!name || name === selected.value.name) return
  const dir = path.value === '/' ? '' : path.value
  try {
    await invoke('fs_rename', {
      id: props.sessionId,
      from: selected.value.path,
      to: `${dir}/${name}`,
    })
    emit('notify', '已重命名')
    load(path.value)
  } catch (e: any) {
    emit('notify', String(e), 'error')
  }
}

async function confirmDelete() {
  if (!selected.value) return
  const ok = await askConfirm(
    '删除确认',
    `确定删除「${selected.value.name}」？若为目录将递归删除全部内容。`,
    true,
  )
  if (!ok) return
  try {
    await invoke('fs_delete', { id: props.sessionId, path: selected.value.path })
    emit('notify', '已删除')
    load(path.value)
  } catch (e: any) {
    emit('notify', String(e), 'error')
  }
}

async function doUpload() {
  const files = await invoke<string[]>('pick_files')
  if (!files.length) return
  try {
    await invoke('transfer_upload', { id: props.sessionId, paths: files, remoteDir: path.value })
    emit('notify', `已加入上传队列（${files.length} 项）`)
  } catch (e: any) {
    emit('notify', String(e), 'error')
  }
}

async function doDownload() {
  if (!selected.value) return
  const dir = await invoke<string | null>('pick_dir')
  if (!dir) return
  try {
    await invoke('transfer_download', {
      id: props.sessionId,
      paths: [selected.value.path],
      localDir: dir,
    })
    emit('notify', '已加入下载队列')
  } catch (e: any) {
    emit('notify', String(e), 'error')
  }
}

function onKey(ev: KeyboardEvent) {
  if (ev.key === 'Enter' && selected.value) openEntry(selected.value)
  if (ev.key === 'Delete' && selected.value) confirmDelete()
}

// 拖拽上传：把文件拖到文件区即上传到当前目录
let unDrop: (() => void) | null = null
onMounted(() => {
  load('/')
  getCurrentWebview()
    .onDragDropEvent(async (ev: any) => {
      if (ev.payload?.type === 'drop' && ev.payload.paths?.length) {
        await invoke('transfer_upload', {
          id: props.sessionId,
          paths: ev.payload.paths,
          remoteDir: path.value,
        })
        emit('notify', `已加入上传队列（${ev.payload.paths.length} 项）`)
      }
    })
    .then((fn: any) => (unDrop = fn))
    .catch(() => {})
})

onBeforeUnmount(() => unDrop?.())

watch(
  () => props.sessionId,
  () => load('/'),
)

defineExpose({ refresh: () => load(path.value) })
</script>

<style scoped>
.badge {
  margin-left: 3px;
  background: var(--accent);
  color: #fff;
  border-radius: 8px;
  font-size: 10px;
  line-height: 14px;
  padding: 0 5px;
}
</style>