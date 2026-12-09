/**
 * 仅开发模式使用的假后端：在没有 Tauri 运行时（例如浏览器里预览 UI）时，
 * 提供与 src-tauri 命令同形的返回值，便于校验布局与样式。
 * 生产构建中 `import.meta.env.DEV` 为 false，本模块会被摇树移除。
 */
import { state, type Account, type SysInfo, type TransferTask } from './store'

const accounts: Account[] = [
  { name: 'prod-web-01', host: '10.20.3.11', port: 22, user: 'root', password: '', key: '', group: '生产环境' },
  { name: 'prod-db-01', host: '10.20.3.21', port: 22, user: 'deploy', password: '', key: '', group: '生产环境' },
  { name: 'stage-web-01', host: '10.30.1.8', port: 2222, user: 'root', password: '', key: '', group: '测试环境' },
  { name: 'backup-nas', host: '10.20.9.5', port: 22, user: 'admin', password: '', key: '', group: '' },
]

const groups = ['生产环境', '测试环境']

const dirEntries = [
  { name: 'assets', path: '/var/www/assets', is_dir: true, is_symlink: false, size: null, perms: 'drwxr-xr-x', mtime: '12-09 09:41' },
  { name: 'backups', path: '/var/www/backups', is_dir: true, is_symlink: false, size: null, perms: 'drwxr-xr-x', mtime: '12-08 23:10' },
  { name: 'index.html', path: '/var/www/index.html', is_dir: false, is_symlink: false, size: 14822, perms: '-rw-r--r--', mtime: '12-09 09:38' },
  { name: 'app.js', path: '/var/www/app.js', is_dir: false, is_symlink: false, size: 486213, perms: '-rw-r--r--', mtime: '12-09 09:38' },
  { name: 'style.css', path: '/var/www/style.css', is_dir: false, is_symlink: false, size: 92411, perms: '-rw-r--r--', mtime: '12-08 18:02' },
  { name: 'nginx.conf', path: '/var/www/nginx.conf', is_dir: false, is_symlink: false, size: 2140, perms: '-rw-r--r--', mtime: '11-28 10:12' },
  { name: 'deploy.sh', path: '/var/www/deploy.sh', is_dir: false, is_symlink: false, size: 3182, perms: '-rwxr-xr-x', mtime: '12-01 15:44' },
  { name: 'access.log', path: '/var/www/access.log', is_dir: false, is_symlink: false, size: 7634921, perms: '-rw-r-----', mtime: '12-09 10:02' },
  { name: 'current', path: '/var/www/current', is_dir: false, is_symlink: true, size: 21, perms: 'lrwxrwxrwx', mtime: '12-09 09:40' },
  { name: 'README.md', path: '/var/www/README.md', is_dir: false, is_symlink: false, size: 4210, perms: '-rw-r--r--', mtime: '10-30 14:22' },
]

const sysinfo: SysInfo = {
  host: 'prod-web-01',
  os: 'Ubuntu 24.04.1 LTS',
  kernel: '6.8.0-51-generic',
  arch: 'x86_64',
  uptime: '12 days, 4 hours',
  cpu_pct: 43,
  cpu_text: '43%',
  mem_pct: 68,
  mem_used: 5412,
  mem_total: 7936,
  disk_pct: 44,
  disk_used: '18G',
  disk_total: '44G',
  disk_mount: '/',
}

const transfers: TransferTask[] = [
  {
    id: 't1', session_id: 's1', name: 'app-2026.12.09.tar.gz', dir: 'up',
    remote: '/var/www/app-2026.12.09.tar.gz', local: 'D:/build/app-2026.12.09.tar.gz',
    total: 193273528, done: 119832576, status: 'running', speed: 4404019, error: '', started: Date.now(),
  },
  {
    id: 't2', session_id: 's1', name: 'release-notes.md', dir: 'down',
    remote: '/var/www/README.md', local: 'D:/downloads/README.md',
    total: 4210, done: 4210, status: 'done', speed: 0, error: '', started: Date.now() - 60000,
  },
  {
    id: 't3', session_id: 's1', name: 'etc-backup.zip', dir: 'down',
    remote: '/var/www/etc-backup.zip', local: 'D:/downloads/etc-backup.zip',
    total: 88123456, done: 12881152, status: 'error', speed: 0, error: '权限不足：Permission denied', started: Date.now() - 120000,
  },
]

export function installMock() {
  if ((window as any).__TAURI_INTERNALS__) return

  ;(window as any).__TAURI_INTERNALS__ = {
    transformCallback: (cb: any) => cb,
    invoke: async (cmd: string, args: any) => {
      switch (cmd) {
        case 'app_info':
          return { version: '0.3.0', download_dir: 'D:/downloads' }
        case 'account_list':
          return accounts
        case 'group_list':
          return groups
        case 'recent_list':
          return [
            { name: 'prod-web-01', host: '10.20.3.11', port: 22, user: 'root', time: '今天 10:02' },
            { name: 'stage-web-01', host: '10.30.1.8', port: 2222, user: 'root', time: '昨天 21:40' },
          ]
        case 'dir_list':
          return { path: '/var/www', entries: dirEntries }
        case 'sys_info':
          return sysinfo
        case 'transfer_list':
          return transfers
        case 'transfer_clear_finished':
          return transfers.filter((t) => t.status === 'running' || t.status === 'pending')
        case 'pick_files':
        case 'pick_dir':
        case 'pick_key':
          return null
        default:
          return null
      }
    },
  }

  state.accounts = accounts
  state.groups = groups
  state.sessions = [
    { id: 's1', name: 'prod-web-01', host: '10.20.3.11', port: 22, user: 'root', latency: 12, status: 'connected' },
  ]
  state.activeId = 's1'
  state.sysinfo['s1'] = sysinfo
  state.transfers = transfers
}