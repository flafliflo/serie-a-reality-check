import { useSyncExternalStore } from 'react'

export type Lang = 'en' | 'de' | 'it'
export const LANGUAGES: [Lang, string][] = [['de', 'Deutsch'], ['en', 'English'], ['it', 'Italiano']]
const known = (l: string | null | undefined): l is Lang => l === 'en' || l === 'de' || l === 'it'

function detect(): Lang {
  try {
    const saved = localStorage.getItem('lang')
    if (known(saved)) return saved
  } catch { /* storage unavailable */ }
  const wanted = typeof navigator === 'undefined' ? [] : (navigator.languages ?? [])
  return wanted.map((l) => l.slice(0, 2)).find(known) ?? 'en'
}

let lang = detect()
const listeners = new Set<() => void>()
if (typeof document !== 'undefined') document.documentElement.lang = lang

export const getLang = () => lang
export function setLang(next: Lang) {
  lang = next
  if (typeof document !== 'undefined') document.documentElement.lang = next
  try { localStorage.setItem('lang', next) } catch { /* not remembered */ }
  listeners.forEach((f) => f())
}
export const useLang = () => useSyncExternalStore((f) => { listeners.add(f); return () => listeners.delete(f) }, getLang)

/** The text for the current language. Every call carries all three, so none can go missing. */
export const tr = <T,>(en: T, de: T, it: T): T => (lang === 'de' ? de : lang === 'it' ? it : en)
export const locale = () => tr('en-GB', 'de-DE', 'it-IT')

const FEMININE = ['FIO', 'JUV', 'LAZ', 'ROM']
/** Italian needs an article before a club: il Milan, la Lazio, l'Inter. */
export function article(id: string, name: string, capital = false): string {
  const a = /^[AEIOU]/.test(name) ? 'l\u2019' : FEMININE.includes(id) ? 'la ' : 'il '
  return (capital ? a[0].toUpperCase() + a.slice(1) : a) + name
}
