import { reactive } from 'vue'

interface DlgState {
  kind: 'text' | 'confirm'
  title: string
  label: string
  value: string
  resolve: (v: any) => void
}

export const dlg = reactive<{ current: DlgState | null }>({ current: null })

export function askText(title: string, label = '', initial = ''): Promise<string | null> {
  return new Promise((resolve) => {
    dlg.current = { kind: 'text', title, label, value: initial, resolve }
  })
}

export function askConfirm(title: string, label: string, danger = false): Promise<boolean> {
  return new Promise((resolve) => {
    dlg.current = { kind: 'confirm', title, label: danger ? 'danger' : '', value: '', resolve }
  })
}