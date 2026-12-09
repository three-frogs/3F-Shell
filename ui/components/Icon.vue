<template>
  <svg
    :width="size"
    :height="size"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    :stroke-width="stroke"
    stroke-linecap="round"
    stroke-linejoin="round"
    class="icon"
    aria-hidden="true"
  >
    <path v-for="(d, i) in paths" :key="i" :d="d" />
    <circle v-for="(c, i) in circles" :key="'c' + i" :cx="c[0]" :cy="c[1]" :r="c[2]" />
  </svg>
</template>

<script setup lang="ts">
import { computed } from 'vue'

const props = withDefaults(
  defineProps<{ name: string; size?: number; stroke?: number }>(),
  { size: 14, stroke: 1.8 },
)

const MAP: Record<string, string[]> = {
  folder: ['M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z'],
  'folder-open': [
    'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v1',
    'M3 9h18l-2.2 8.2a2 2 0 0 1-1.9 1.8H5a2 2 0 0 1-2-2z',
  ],
  file: ['M13 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9z', 'M13 3v6h6'],
  link: [
    'M10 13a5 5 0 0 0 7 0l2-2a5 5 0 0 0-7-7l-1 1',
    'M14 11a5 5 0 0 0-7 0l-2 2a5 5 0 0 0 7 7l1-1',
  ],
  server: [
    'M4 5h16v5H4z',
    'M4 14h16v5H4z',
    'M7.5 7.5h.01',
    'M7.5 16.5h.01',
  ],
  search: ['M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14z', 'M20 20l-4.2-4.2'],
  plus: ['M12 5v14', 'M5 12h14'],
  minus: ['M5 12h14'],
  upload: ['M12 16V4', 'M7 9l5-5 5 5', 'M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2'],
  download: ['M12 4v12', 'M7 11l5 5 5-5', 'M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2'],
  refresh: ['M20 11a8 8 0 1 0-2 6', 'M20 5v6h-6'],
  'arrow-up': ['M12 19V5', 'M6 11l6-6 6 6'],
  'arrow-left': ['M19 12H5', 'M11 18l-6-6 6-6'],
  'chevron-down': ['M6 9l6 6 6-6'],
  'folder-plus': [
    'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',
    'M12 11v5',
    'M9.5 13.5h5',
  ],
  trash: ['M4 7h16', 'M9 7V5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2', 'M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12'],
  edit: ['M4 20h4l10-10a2.8 2.8 0 0 0-4-4L4 16z', 'M13.5 6.5l4 4'],
  close: ['M6 6l12 12', 'M18 6L6 18'],
  check: ['M4 12.5l5 5L20 6.5'],
  alert: ['M12 3l9 16H3z', 'M12 9v5', 'M12 17h.01'],
  key: [
    'M14 7a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z',
    'M11.4 11.4L4 19v1h2v1h2',
  ],
  layers: ['M12 3l9 5-9 5-9-5z', 'M3 13l9 5 9-5', 'M3 17l9 5 9-5'],
  list: ['M8 6h12', 'M8 12h12', 'M8 18h12', 'M4 6h.01', 'M4 12h.01', 'M4 18h.01'],
  home: ['M4 11l8-7 8 7', 'M6 10v10h12V10'],
  clock: ['M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16z', 'M12 8v4.2l3 1.8'],
  terminal: ['M4 5h16v14H4z', 'M7 10l2.5 2.5L7 15', 'M12.5 15H17'],
  x: ['M6 6l12 12', 'M18 6L6 18'],
  eye: ['M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z'],
  'chevron-right': ['M9 6l6 6-6 6'],
}

const paths = computed(() => MAP[props.name] || MAP.file)
const circles = computed<[number, number, number][]>(() => [])
</script>

<style scoped>
.icon {
  display: block;
  flex-shrink: 0;
}
</style>