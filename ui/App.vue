<template>
  <div class="app">
    <div class="body">
      <Sidebar
        @new-account="openAccountForm()"
        @edit="(a) => openAccountForm(a)"
        @connect="connectAccount"
        @remove="removeAccount"
        @move="openMove"
        @manage-groups="groupModal = true"
        @rename-group="renameGroupDialog"
        @delete-group="deleteGroupDialog"
      />

      <div class="main">
        <!-- 标签栏 -->
        <div class="tabbar">
          <div
            v-for="s in state.sessions"
            :key="s.id"
            class="tab"
            :class="{ active: s.id === state.activeId }"
            @click="state.activeId = s.id"
            @mousedown.middle.prevent="closeSession(s.id)"
          >
            <span class="dot"></span>
            <span class="tname" :title="s.user + '@' + s.host">{{ s.name }}</span>
            <button class="close" title="关闭连接" @click.stop="closeSession(s.id)">
              <Icon name="close" :size="11" />
            </button>
          </div>
          <button class="tab-add" title="新建连接" @click="openAccountForm()">
            <Icon name="plus" :size="14" />
          </button>
        </div>

        <!-- 有会话：终端 + 文件 -->
        <template v-if="activeSession">
          <div class="term-host">
            <div v-for="s in state.sessions" v-show="s.id === state.activeId" :key="s.id" class="term-wrap">
              <TerminalView :session-id="s.id" :active="s.id === state.activeId" />
            </div>
          </div>

          <FilePanel
            :session-id="activeSession.id"
            :show-queue="state.showQueue"
            @toggle-queue="state.showQueue = !state.showQueue"
            @notify="toast"
          >
            <template #aside>
              <TransferQueue v-if="state.showQueue" @notify="toast" />
            </template>
          </FilePanel>
        </template>

        <!-- 无会话：快速连接 -->
        <div v-else class="quick">
          <div class="quick-inner">
            <h2>连接到服务器</h2>
            <div class="sub">支持 SSH 密钥 / 密码登录，密钥可从本机一键导入</div>
            <div class="quick-row">
              <input
                v-model="quick.host"
                class="grow"
                placeholder="用户名@主机地址，如 root@192.168.1.10"
                spellcheck="false"
                @keydown.enter="quickConnect"
              />
              <input v-model="quick.port" style="width: 66px" placeholder="22" @keydown.enter="quickConnect" />
              <button class="btn primary" style="height: 34px" :disabled="connecting" @click="quickConnect">
                {{ connecting ? '连接中…' : '连接' }}
              </button>
            </div>
            <div class="quick-row">
              <input
                v-model="quick.password"
                class="grow"
                type="password"
                placeholder="密码（密钥登录可留空）"
                @keydown.enter="quickConnect"
              />
              <button class="btn" style="height: 34px" @click="importKey">
                <span style="display: inline-flex; align-items: center; gap: 5px">
                  <Icon name="key" :size="13" />
                  {{ quick.key ? '已导入密钥' : '导入密钥' }}
                </span>
              </button>
            </div>
            <div class="quick-hint">
              {{ quick.key ? '私钥：' + quick.key : 'SSH 密钥认证：选择 ~/.ssh 下的私钥文件（id_rsa / id_ed25519）' }}
            </div>
            <div v-if="quickError" class="form-error">{{ quickError }}</div>

            <div class="recent-title">
              <span>最近会话</span>
              <button v-if="state.recent.length" class="icon-btn" title="清空" @click="clearRecent">
                <Icon name="trash" :size="12" />
              </button>
            </div>
            <div v-if="state.recent.length === 0" class="empty-hint" style="text-align: left; padding: 6px 0">
              暂无记录
            </div>
            <div
              v-for="r in state.recent"
              :key="r.host + r.port + r.user"
              class="recent-item"
              @click="connectRecent(r)"
            >
              <span class="s-ico" style="width: 26px; height: 26px">
                <Icon name="server" :size="13" />
              </span>
              <span class="recent-main">
                <div class="recent-l1">{{ r.name }} · {{ r.host }}</div>
                <div class="recent-l2">{{ r.user }}@{{ r.host }}:{{ r.port }}</div>
              </span>
              <span class="recent-time">{{ r.time }}</span>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- 状态栏 -->
    <div class="statusbar">
      <span class="sb-item">
        <i class="sb-dot" :class="{ off: !activeSession }"></i>
        {{ activeSession ? '已连接 ' + activeSession.user + '@' + activeSession.host : '未连接' }}
      </span>
      <span class="sb-item">延迟 {{ activeSession ? activeSession.latency + 'ms' : '—' }}</span>
      <span class="sb-item">UTF-8</span>
      <span class="sb-item">SSH-2.0</span>
      <span class="sb-item">文件传输 {{ runningCount ? runningCount + ' 进行中' : '空闲' }}</span>
      <span class="sb-item sb-right">{{ clock }}</span>
    </div>

    <!-- 账号编辑 -->
    <div v-if="accForm.open" class="mask" @mousedown.self="accForm.open = false">
      <div class="modal">
        <div class="modal-head">
          <span class="modal-title">{{ accForm.isEdit ? '编辑服务器' : '新增服务器' }}</span>
          <button class="icon-btn" @click="accForm.open = false"><Icon name="close" :size="13" /></button>
        </div>
        <div class="modal-body">
          <div class="field">
            <label>名称</label>
            <input v-model="accForm.form.name" placeholder="生产环境 · prod-web-01" />
          </div>
          <div class="row-2">
            <div class="field">
              <label>主机地址</label>
              <input v-model="accForm.form.host" placeholder="192.168.1.10" spellcheck="false" />
            </div>
            <div class="field">
              <label>端口</label>
              <input v-model.number="accForm.form.port" placeholder="22" />
            </div>
          </div>
          <div class="field">
            <label>用户名</label>
            <input v-model="accForm.form.user" placeholder="root" spellcheck="false" />
          </div>
          <div class="field">
            <label>密码</label>
            <input v-model="accForm.form.password" type="password" placeholder="留空则使用密钥登录" />
          </div>
          <div class="field">
            <label>私钥文件</label>
            <div class="with-btn">
              <input v-model="accForm.form.key" placeholder="可选，如 C:\Users\me\.ssh\id_rsa" readonly />
              <button class="btn" style="height: 32px" @click="chooseKey">选择</button>
            </div>
          </div>
          <div class="field">
            <label>分组</label>
            <input v-model="accForm.form.group" list="group-options" placeholder="留空为未分组" />
            <datalist id="group-options">
              <option v-for="g in state.groups" :key="g" :value="g" />
            </datalist>
          </div>
          <div v-if="accForm.error" class="form-error">{{ accForm.error }}</div>
        </div>
        <div class="modal-foot">
          <button class="btn" @click="accForm.open = false">取消</button>
          <button class="btn" @click="saveAndConnect">保存并连接</button>
          <button class="btn primary" @click="saveAccountForm">保存</button>
        </div>
      </div>
    </div>

    <!-- 分组管理 -->
    <div v-if="groupModal" class="mask" @mousedown.self="groupModal = false">
      <div class="modal">
        <div class="modal-head">
          <span class="modal-title">分组管理</span>
          <button class="icon-btn" @click="groupModal = false"><Icon name="close" :size="13" /></button>
        </div>
        <div class="modal-body">
          <div class="field">
            <label>新建分组</label>
            <div class="with-btn">
              <input v-model="newGroupName" placeholder="如：生产环境 / 测试环境" @keydown.enter="addGroup" />
              <button class="btn primary" style="height: 32px" @click="addGroup">添加</button>
            </div>
          </div>
          <div v-if="state.groups.length === 0" class="empty-hint">暂无分组</div>
          <div v-for="g in state.groups" :key="g" class="g-row">
            <Icon name="layers" :size="13" style="color: #64748b" />
            <span class="g-name">{{ g }}</span>
            <span class="g-count">{{ countInGroup(g) }} 台</span>
            <span class="spacer"></span>
            <button class="icon-btn" title="重命名" @click="renameGroupDialog(g)">
              <Icon name="edit" :size="12" />
            </button>
            <button class="icon-btn" title="删除" @click="deleteGroupDialog(g)">
              <Icon name="trash" :size="12" />
            </button>
          </div>
        </div>
        <div class="modal-foot">
          <button class="btn" @click="groupModal = false">关闭</button>
        </div>
      </div>
    </div>

    <!-- 移动到分组 -->
    <div v-if="moveTarget" class="mask" @mousedown.self="moveTarget = null">
      <div class="modal" style="width: 380px">
        <div class="modal-head"><span class="modal-title">移动到分组</span></div>
        <div class="modal-body">
          <div class="sub" style="color: var(--text-3); font-size: 12px; margin-bottom: 10px">
            {{ moveTarget.name || moveTarget.host }}
          </div>
          <div
            v-for="opt in moveOptions"
            :key="opt"
            class="f-row"
            style="grid-template-columns: 1fr; cursor: pointer; border-radius: 5px"
            @click="doMove(opt)"
          >
            <div class="name">
              <Icon :name="opt ? 'layers' : 'folder'" :size="13" />
              <span>{{ opt || '未分组' }}</span>
              <span v-if="opt === moveTarget.group" class="dim" style="margin-left: auto">当前</span>
            </div>
          </div>
        </div>
        <div class="modal-foot">
          <button class="btn" @click="moveTarget = null">取消</button>
        </div>
      </div>
    </div>

    <DialogHost />
    <div class="toasts">
      <div v-for="t in toasts" :key="t.id" class="toast" :class="t.kind">{{ t.msg }}</div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import Sidebar from './components/Sidebar.vue'
import TerminalView from './components/TerminalView.vue'
import FilePanel from './components/FilePanel.vue'
import TransferQueue from './components/TransferQueue.vue'
import Icon from './components/Icon.vue'
import DialogHost from './components/DialogHost.vue'
import {
  bootstrap,
  closeSession,
  connect,
  createGroup,
  deleteAccount,
  deleteGroup,
  moveAccount,
  nowClock,
  refreshAccounts,
  renameGroup,
  saveAccount,
  startSysPoll,
  state,
  stopSysPoll,
  type Account,
  type RecentItem,
} from './lib/store'
import { askConfirm, askText } from './lib/dialog'

const clock = ref(nowClock())
let clockTimer: number | undefined

const activeSession = computed(() => state.sessions.find((s) => s.id === state.activeId))
const runningCount = computed(
  () => state.transfers.filter((t) => t.status === 'running' || t.status === 'pending').length,
)

// ---- 快速连接 ----
const quick = reactive({ host: '', port: '22', password: '', key: '' })
const quickError = ref('')
const connecting = ref(false)

async function importKey() {
  const p = await invoke<string | null>('pick_key')
  if (p) quick.key = p
}

async function quickConnect() {
  quickError.value = ''
  const raw = quick.host.trim()
  if (!raw) {
    quickError.value = '请输入主机地址'
    return
  }
  let user = ''
  let host = raw
  if (raw.includes('@')) {
    const idx = raw.indexOf('@')
    user = raw.slice(0, idx)
    host = raw.slice(idx + 1)
  }
  connecting.value = true
  try {
    await connect({
      name: `${host}`,
      host,
      port: Number(quick.port) || 22,
      user: user || 'root',
      password: quick.password || undefined,
      key: quick.key || undefined,
      remember: true,
    })
    quick.password = ''
    quickError.value = ''
  } catch (e: any) {
    quickError.value = String(e)
  } finally {
    connecting.value = false
  }
}

async function connectRecent(r: RecentItem) {
  const acc = state.accounts.find((a) => a.host === r.host && a.user === r.user)
  if (acc) return connectAccount(acc)
  try {
    await connect({
      name: r.name || r.host,
      host: r.host,
      port: r.port,
      user: r.user,
      remember: true,
    })
  } catch (e: any) {
    toast(String(e), 'error')
  }
}

async function clearRecent() {
  await invoke('recent_clear')
  state.recent = []
}

// ---- 账号 ----
const accForm = reactive({
  open: false,
  isEdit: false,
  error: '',
  form: { name: '', host: '', port: 22, user: '', password: '', key: '', group: '' } as Account,
})

function openAccountForm(a?: Account) {
  accForm.isEdit = !!a
  accForm.error = ''
  accForm.form = a
    ? { ...a }
    : { name: '', host: '', port: 22, user: '', password: '', key: '', group: '' }
  accForm.open = true
}

async function chooseKey() {
  const p = await invoke<string | null>('pick_key')
  if (p) accForm.form.key = p
}

async function saveAccountForm() {
  accForm.error = ''
  try {
    await saveAccount({ ...accForm.form, port: Number(accForm.form.port) || 22 })
    accForm.open = false
    toast('已保存')
  } catch (e: any) {
    accForm.error = String(e)
  }
}

async function saveAndConnect() {
  accForm.error = ''
  try {
    const acc = { ...accForm.form, port: Number(accForm.form.port) || 22 }
    await saveAccount(acc)
    accForm.open = false
    await connectAccount(acc)
  } catch (e: any) {
    accForm.error = String(e)
  }
}

async function connectAccount(a: Account) {
  const exist = state.sessions.find(
    (s) => s.host === a.host && s.port === a.port && s.user === a.user,
  )
  if (exist) {
    state.activeId = exist.id
    return
  }
  try {
    await connect({
      name: a.name || a.host,
      host: a.host,
      port: a.port,
      user: a.user,
      password: a.password || undefined,
      key: a.key || undefined,
      group: a.group,
      remember: true,
    })
    toast(`已连接 ${a.user || 'root'}@${a.host}`)
  } catch (e: any) {
    toast(String(e), 'error')
  }
}

async function removeAccount(a: Account) {
  const ok = await askConfirm('删除服务器', `确定删除「${a.name || a.host}」？`, true)
  if (!ok) return
  await deleteAccount(a)
  toast('已删除')
}

// ---- 分组 ----
const groupModal = ref(false)
const newGroupName = ref('')
const moveTarget = ref<Account | null>(null)
const moveOptions = computed(() => ['', ...state.groups])

function countInGroup(g: string) {
  return state.accounts.filter((a) => a.group === g).length
}

async function addGroup() {
  if (!newGroupName.value.trim()) return
  try {
    await createGroup(newGroupName.value.trim())
    newGroupName.value = ''
    toast('分组已创建')
  } catch (e: any) {
    toast(String(e), 'error')
  }
}

async function renameGroupDialog(g: string) {
  const name = await askText('重命名分组', `当前名称：${g}`, g)
  if (!name || name === g) return
  try {
    await renameGroup(g, name)
    toast('分组已重命名')
  } catch (e: any) {
    toast(String(e), 'error')
  }
}

async function deleteGroupDialog(g: string) {
  const ok = await askConfirm('删除分组', `删除「${g}」后，组内服务器将移至未分组。`, true)
  if (!ok) return
  await deleteGroup(g)
  toast('分组已删除')
}

function openMove(a: Account) {
  moveTarget.value = a
}

async function doMove(group: string) {
  if (!moveTarget.value) return
  await moveAccount(moveTarget.value, group)
  moveTarget.value = null
  toast('已移动')
}

// ---- toast ----
interface Toast {
  id: number
  msg: string
  kind: string
}
const toasts = ref<Toast[]>([])
let toastId = 1
function toast(msg: string, kind = '') {
  const id = toastId++
  toasts.value.push({ id, msg, kind })
  window.setTimeout(() => {
    toasts.value = toasts.value.filter((t) => t.id !== id)
  }, 3200)
}

watch(
  () => state.activeId,
  (id) => {
    if (id) startSysPoll()
    else stopSysPoll()
  },
)

onMounted(async () => {
  clockTimer = window.setInterval(() => (clock.value = nowClock()), 1000)
  try {
    await bootstrap()
    // 打开时加载传输历史
    state.transfers = await invoke<any[]>('transfer_list')
  } catch (e) {
    toast('初始化失败：' + String(e), 'error')
  }
})

onBeforeUnmount(() => {
  if (clockTimer) window.clearInterval(clockTimer)
  stopSysPoll()
})
</script>

<style scoped>
.term-host {
  flex: 0 0 52%;
  min-height: 140px;
  display: flex;
  background: #0f1115;
}
.term-host > .term-wrap {
  flex: 1;
  min-width: 0;
}
</style>