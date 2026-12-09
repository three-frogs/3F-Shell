<template>
  <aside class="sidebar">
    <div class="side-section servers">
      <div class="side-head">
        <span class="side-title">服务器</span>
        <span class="side-count">{{ state.accounts.length }}</span>
        <button class="tb-btn" style="height: 24px; padding: 0 7px" @click="emit('new-account')">
          <Icon name="plus" :size="12" />
          <span>新建</span>
        </button>
        <button
          class="tb-btn"
          style="height: 24px; padding: 0 7px"
          title="分组管理"
          @click="emit('manage-groups')"
        >
          <Icon name="layers" :size="12" />
          <span>分组</span>
        </button>
      </div>

      <div class="search-box">
        <Icon name="search" :size="13" class="ico" />
        <input v-model="keyword" placeholder="搜索服务器 / 主机 / 分组" spellcheck="false" />
      </div>

      <div class="side-body">
        <template v-for="g in grouped" :key="g.name">
          <div
            class="group-head"
            :class="{ collapsed: g.collapsed }"
            @click="toggle(g.name)"
          >
            <span class="arrow">
              <Icon name="chevron-down" :size="12" />
            </span>
            <span class="gname">{{ g.name || '未分组' }}</span>
            <span class="gcount">{{ g.items.length }}</span>
            <span v-if="g.name" class="gacts" @click.stop>
              <button class="icon-btn" title="重命名分组" @click="emit('rename-group', g.name)">
                <Icon name="edit" :size="12" />
              </button>
              <button class="icon-btn" title="删除分组" @click="emit('delete-group', g.name)">
                <Icon name="trash" :size="12" />
              </button>
            </span>
          </div>
          <template v-if="!g.collapsed">
            <div
              v-for="a in g.items"
              :key="a.host + a.port + a.user"
              class="server-item"
              :class="{ active: isActive(a) }"
              @dblclick="emit('connect', a)"
              @click="selectedKey = a.host + a.port + a.user"
            >
              <span class="s-ico">
                <Icon name="server" :size="13" />
              </span>
              <span class="s-main">
                <div class="s-name">{{ a.name || a.host }}</div>
                <div class="s-sub">{{ a.user ? a.user + '@' : '' }}{{ a.host }}:{{ a.port }}</div>
              </span>
              <span class="s-acts" @click.stop>
                <button class="icon-btn" title="连接" @click="emit('connect', a)">
                  <Icon name="terminal" :size="12" />
                </button>
                <button class="icon-btn" title="编辑" @click="emit('edit', a)">
                  <Icon name="edit" :size="12" />
                </button>
                <button class="icon-btn" title="移动到分组" @click="emit('move', a)">
                  <Icon name="layers" :size="12" />
                </button>
                <button class="icon-btn" title="删除" @click="emit('remove', a)">
                  <Icon name="trash" :size="12" />
                </button>
              </span>
            </div>
          </template>
        </template>
        <div v-if="grouped.length === 0" class="empty-hint">
          暂无服务器
          <br />
          点「新建」或右侧快速连接
        </div>
      </div>
    </div>

    <div
      class="splitter-h"
      :class="{ dragging: dragging }"
      @mousedown.prevent="startDrag"
    ></div>

    <div class="side-section sys" :style="{ height: sysH + 'px' }">
      <div class="side-head" style="padding-bottom: 4px">
        <span class="side-title">系统信息</span>
        <span v-if="sys" class="side-count">{{ sys.arch || '' }}</span>
      </div>
      <div class="sys-body">
        <template v-if="sys">
          <div class="metric">
            <div class="metric-head">
              <span>CPU</span>
              <span class="metric-val">{{ pctText(sys.cpu_pct) }}</span>
            </div>
            <div class="bar" :class="barClass(sys.cpu_pct)">
              <i :style="{ width: Math.min(100, sys.cpu_pct) + '%' }"></i>
            </div>
            <div v-if="sys.cpu_pct > 40" class="metric-warn">
              <Icon name="alert" :size="11" :stroke="2" />
              已超过预警阈值 40%
            </div>
          </div>

          <div class="metric">
            <div class="metric-head">
              <span>内存</span>
              <span class="metric-val">{{ pctText(sys.mem_pct) }}</span>
            </div>
            <div class="bar" :class="barClass(sys.mem_pct)">
              <i :style="{ width: Math.min(100, sys.mem_pct) + '%' }"></i>
            </div>
            <div class="kv" style="padding-top: 3px">
              <span class="k">用量</span>
              <span class="v">{{ memText }}</span>
            </div>
          </div>

          <div class="metric">
            <div class="metric-head">
              <span>硬盘</span>
              <span class="metric-val">{{ pctText(sys.disk_pct) }}</span>
            </div>
            <div class="bar" :class="barClass(sys.disk_pct)">
              <i :style="{ width: Math.min(100, sys.disk_pct) + '%' }"></i>
            </div>
            <div v-if="sys.disk_pct > 40" class="metric-warn">
              <Icon name="alert" :size="11" :stroke="2" />
              已超过预警阈值 40%
            </div>
            <div class="kv" style="padding-top: 3px">
              <span class="k">分区</span>
              <span class="v">
                {{ sys.disk_mount || '/' }} · {{ sys.disk_used }} / {{ sys.disk_total }}
              </span>
            </div>
          </div>

          <div class="kv"><span class="k">主机名</span><span class="v">{{ sys.host || '—' }}</span></div>
          <div class="kv"><span class="k">系统</span><span class="v">{{ sys.os || '—' }}</span></div>
          <div class="kv"><span class="k">内核</span><span class="v">{{ sys.kernel || '—' }}</span></div>
          <div class="kv"><span class="k">架构</span><span class="v">{{ sys.arch || '—' }}</span></div>
          <div class="kv"><span class="k">运行</span><span class="v">{{ sys.uptime || '—' }}</span></div>
        </template>
        <div v-else class="sys-placeholder">
          连接服务器后显示
          <br />
          CPU / 内存 / 硬盘 与系统详情
        </div>
      </div>
    </div>
  </aside>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { state, type Account } from '../lib/store'
import Icon from './Icon.vue'

const emit = defineEmits<{
  (e: 'connect', a: Account): void
  (e: 'edit', a: Account): void
  (e: 'remove', a: Account): void
  (e: 'move', a: Account): void
  (e: 'new-account'): void
  (e: 'manage-groups'): void
  (e: 'rename-group', name: string): void
  (e: 'delete-group', name: string): void
}>()

const keyword = ref('')
const selectedKey = ref('')
const collapsed = ref<Record<string, boolean>>({})
const sysH = ref(340)
const dragging = ref(false)

const sys = computed(() => state.sysinfo[state.activeId])

const memText = computed(() => {
  if (!sys.value) return '—'
  const g = (mb: number) => (mb >= 1024 ? `${(mb / 1024).toFixed(1)}G` : `${mb}M`)
  return `${g(sys.value.mem_used)} / ${g(sys.value.mem_total)}`
})

const grouped = computed(() => {
  const kw = keyword.value.trim().toLowerCase()
  const match = (a: Account) =>
    !kw ||
    a.name.toLowerCase().includes(kw) ||
    a.host.toLowerCase().includes(kw) ||
    a.user.toLowerCase().includes(kw) ||
    a.group.toLowerCase().includes(kw)
  const order: string[] = []
  const map = new Map<string, Account[]>()
  for (const a of state.accounts) {
    const g = a.group || ''
    if (!map.has(g)) {
      map.set(g, [])
      order.push(g)
    }
    if (match(a)) map.get(g)!.push(a)
  }
  for (const g of state.groups) {
    if (!map.has(g)) {
      map.set(g, [])
      order.push(g)
    }
  }
  return order
    .map((name) => ({ name, items: map.get(name) || [], collapsed: !!collapsed.value[name] }))
    .filter((g) => g.items.length > 0 || (!!g.name && !kw))
})

function toggle(name: string) {
  collapsed.value[name] = !collapsed.value[name]
}

function isActive(a: Account) {
  const s = state.sessions.find((x) => x.id === state.activeId)
  return !!s && s.host === a.host && s.port === a.port && s.user === a.user
}

function pctText(v: number) {
  return `${Math.round(v)}%`
}

function barClass(v: number) {
  if (v >= 85) return 'danger'
  if (v > 40) return 'warn'
  return ''
}

function startDrag(ev: MouseEvent) {
  dragging.value = true
  const startY = ev.clientY
  const startH = sysH.value
  const move = (e: MouseEvent) => {
    const next = Math.max(160, Math.min(window.innerHeight - 260, startH - (e.clientY - startY)))
    sysH.value = next
  }
  const up = () => {
    dragging.value = false
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

onBeforeUnmount(() => {
  dragging.value = false
})
</script>