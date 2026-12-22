import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react'
import { calm } from './router'

export const easeInOut = (x: number) => (x < 0.5 ? 4 * x ** 3 : 1 - (-2 * x + 2) ** 3 / 2)

/** A number that rolls to its new value. */
export function useTween(value: number, ms = 320): number {
  const [shown, setShown] = useState(value)
  const from = useRef(value)
  useEffect(() => {
    if (calm() || from.current === value) {
      from.current = value
      setShown(value)
      return
    }
    const start = performance.now()
    const origin = from.current
    let frame = requestAnimationFrame(function tick(now) {
      const x = Math.min(1, Math.max(0, (now - start) / ms))
      from.current = origin + (value - origin) * (1 - (1 - x) ** 3)
      setShown(from.current)
      if (x < 1) frame = requestAnimationFrame(tick)
    })
    return () => cancelAnimationFrame(frame)
  }, [value, ms])
  return shown
}

/** Rows with data-key glide to their new places whenever the order changes. */
export function useFlip(ref: RefObject<HTMLElement | null>, order: string) {
  const tops = useRef(new Map<string, number>())
  useLayoutEffect(() => {
    const next = new Map<string, number>()
    for (const el of ref.current?.querySelectorAll<HTMLElement>('[data-key]') ?? []) {
      const key = el.dataset.key!
      next.set(key, el.offsetTop)
      const before = tops.current.get(key)
      if (before !== undefined && before !== el.offsetTop && !calm())
        el.animate([{ transform: `translateY(${before - el.offsetTop}px)` }, { transform: 'none' }], { duration: 320, easing: 'cubic-bezier(.2,.8,.2,1)' })
    }
    tops.current = next
  }, [ref, order])
}

export function useWidth(ref: RefObject<HTMLElement | null>, initial = 640): number {
  const [width, setWidth] = useState(initial)
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    setWidth(el.clientWidth)
    const watch = new ResizeObserver(() => setWidth(el.clientWidth))
    watch.observe(el)
    return () => watch.disconnect()
  }, [ref])
  return width
}
