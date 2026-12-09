import { reactive } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export interface Account {
  name: string
  host: string
  port: number
  user: string
  password: string
  key: string
  group: string
}

export interface RecentItem {
  name: string
  host: string
  port: number
  user: string
  time: string
}

export interface Session {
  id: string
  name: string
  host: string
  port: number
  user: string
  latency: number
  status: string
}

export interface SysInfo {
  host: string
  os: string
  kernel: string
  arch: string
  uptime: string
  cpu_pct: number
  cpu_text: string
  mem_pct: number
  mem_used: number
  mem_total: number
  disk_pct: number
  disk_used: string
  disk_total: string
  disk_mount: string
}

export interface TransferTask {
  id: string
  session_id: string
  name: string
  dir: 'up' | 'down'
  remote: string
  local: string
  total: number
  done: number
  status: 'pending' | 'running' | 'done' | 'error' | 'canceled'
  speed: number
  error: string
  started: number
}

export const state = reactive({
  accounts: [] as Account[],
  groups: [] as string[],
  recent: [] as RecentItem[],
  sessions: [] as Session[],
  activeId: '' as string,
  transfers: [] as TransferTask[],
  sysinfo: {} as Record<string, SysInfo>,
  showQueue: true,
  ready: false,
  version: '0.3.0',
  downloadDir: '',
})

/** 终端数据回调注册表：sessionId -> handler */
const termHandlers = new Map<string, (b64: string) => void>()
const closeHandlers = new Map<string, () => void>()

export function onTermData(id: string, fn: (b64: string) => void) {
  termHandlers.set(id, fn)
  return () => termHandlers.delete(id)
}

export function onTermClose(id: string, fn: () => void) {
  closeHandlers.set(id, fn)
  return () => closeHandlers.delete(id)
}

export async function bootstrap() {
  await listen<{ id: string; data: string }>('term:data', (e) => {
    termHandlers.get(e.payload.id)?.(e.payload.data)
  })
  await listen<{ id: string }>('term:closed', (e) => {
    closeHandlers.get(e.payload.id)?.()
  })
  await listen<TransferTask[]>('transfer:update', (e) => {
    state.transfers = e.payload
  })
  const info = await invoke<any>('app_info')
  state.version = info.version
  state.downloadDir = info.download_dir
  await refreshAll()
  state.ready = true
}

export async function refreshAll() {
  const [accounts, groups, recent] = await Promise.all([
    invoke<Account[]>('account_list'),
    invoke<string[]>('group_list'),
    invoke<RecentItem[]>('recent_list'),
  ])
  state.accounts = accounts
  state.groups = groups
  state.recent = recent
}

export async function refreshAccounts() {
  const [accounts, groups] = await Promise.all([
    invoke<Account[]>('account_list'),
    invoke<string[]>('group_list'),
  ])
  state.accounts = accounts
  state.groups = groups
}

export async function saveAccount(acc: Account) {
  state.accounts = await invoke<Account[]>('account_save', { account: acc })
  state.groups = await invoke<string[]>('group_list')
}

export async function deleteAccount(acc: Account) {
  state.accounts = await invoke<Account[]>('account_delete', {
    host: acc.host,
    port: acc.port,
    user: acc.user,
  })
}

export async function moveAccount(acc: Account, group: string) {
  state.accounts = await invoke<Account[]>('account_move', {
    host: acc.host,
    port: acc.port,
    user: acc.user,
    group,
  })
}

export async function createGroup(name: string) {
  state.groups = await invoke<string[]>('group_create', { name })
}

export async function renameGroup(oldName: string, newName: string) {
  state.groups = await invoke<string[]>('group_rename', { old: oldName, new: newName })
  await refreshAccounts()
}

export async function deleteGroup(name: string) {
  state.groups = await invoke<string[]>('group_delete', { name })
  await refreshAccounts()
}

export async function connect(req: {
  name: string
  host: string
  port: number
  user: string
  password?: string
  key?: string
  group?: string
  remember?: boolean
}) {
  const s = await invoke<any>('ssh_connect', { req })
  const session: Session = {
    id: s.id,
    name: s.name,
    host: s.host,
    port: s.port,
    user: s.user,
    latency: s.latency_ms,
    status: 'connected',
  }
  state.sessions.push(session)
  state.activeId = session.id
  state.recent = await invoke<RecentItem[]>('recent_list')
  return session
}

export async function closeSession(id: string) {
  try {
    await invoke('ssh_disconnect', { id })
  } catch {
    /* 已断开 */
  }
  state.sessions = state.sessions.filter((s) => s.id !== id)
  delete state.sysinfo[id]
  if (state.activeId === id) {
    state.activeId = state.sessions.length ? state.sessions[state.sessions.length - 1].id : ''
  }
}

export function activeSession(): Session | undefined {
  return state.sessions.find((s) => s.id === state.activeId)
}

/** 轮询系统信息（2s） */
let pollTimer: number | undefined
export function startSysPoll() {
  stopSysPoll()
  const tick = async () => {
    const id = state.activeId
    if (!id) return
    try {
      state.sysinfo[id] = await invoke<SysInfo>('sys_info', { id })
    } catch {
      /* 忽略单次失败 */
    }
  }
  tick()
  pollTimer = window.setInterval(tick, 2000)
}

export function stopSysPoll() {
  if (pollTimer) window.clearInterval(pollTimer)
  pollTimer = undefined
}

export function fmtSize(bytes?: number | null): string {
  if (bytes == null) return '—'
  if (bytes < 1024) return `${bytes} B`
  const units = ['KB', 'MB', 'GB', 'TB']
  let v = bytes / 1024
  let i = 0
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024
    i++
  }
  return `${v.toFixed(v >= 100 ? 0 : 1)} ${units[i]}`
}

export function fmtSpeed(bytes: number): string {
  if (!bytes) return ''
  return `${fmtSize(bytes)}/s`
}

export function nowClock(): string {
  const d = new Date()
  const p = (n: number) => String(n).padStart(2, '0')
  return `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`
}