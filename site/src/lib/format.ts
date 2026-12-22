import { getLang, locale, tr } from './i18n'

/** A place in the table: 8th, 8., 8ª. */
export function ordinal(n: number): string {
  if (getLang() === 'de') return `${n}.`
  if (getLang() === 'it') return `${n}ª`
  const tail = n % 100 >= 11 && n % 100 <= 13 ? 'th' : (['th', 'st', 'nd', 'rd'][n % 10] ?? 'th')
  return n + tail
}
/** Finishes "They are ...": top, auf Platz 1, in testa. */
export const place = (n: number) => tr(n === 1 ? 'top' : ordinal(n), `auf Platz ${n}`, n === 1 ? 'in testa' : `in ${n}ª posizione`)
export const num = (n: number, digits = 0) => n.toLocaleString(locale(), { minimumFractionDigits: digits, maximumFractionDigits: digits })
export function percent(p: number): string {
  if (p < 0.005) return '<1%'
  if (p > 0.995) return '>99%'
  return Math.round(p * 100) + '%'
}
/** Signed number with a real minus sign, so the direction never depends on colour. */
export function signed(n: number, digits = 0): string {
  const s = Math.abs(n).toFixed(digits)
  return (Number(s) === 0 ? '' : n > 0 ? '+' : '\u2212') + num(Number(s), digits)
}
export const tone = (n: number, neutral = 0.5) => (Math.abs(n) < neutral ? 'even' : n > 0 ? 'above' : 'below')
export function oneIn(p: number): string {
  if (p <= 0) return tr('less than 1 in 10,000', 'weniger als 1 zu 10.000', 'meno di 1 su 10.000')
  const n = 1 / p
  if (n < 1.5) return tr('very likely', 'sehr wahrscheinlich', 'molto probabile')
  const r = (n < 20 ? Math.round(n) : n < 200 ? Math.round(n / 5) * 5 : Math.round(n / 100) * 100).toLocaleString(locale(), { useGrouping: 'always' } as Intl.NumberFormatOptions)
  return tr(`about 1 in ${r}`, `etwa 1 von ${r}`, `circa 1 su ${r}`)
}
export const day = (iso: string) => new Date(iso + (iso.length === 10 ? 'T12:00:00Z' : '')).toLocaleDateString(locale(), { day: 'numeric', month: 'long' })
export const plural = (n: number, one: string, many = one + 's') => `${n} ${n === 1 ? one : many}`
export const fold = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').replace(/ø/gi, 'o').replace(/ł/gi, 'l').replace(/đ/gi, 'd').toLowerCase()
