import { onBeforeUnmount, ref, type Ref } from 'vue'

/**
 * Sticky-to-bottom auto-scroll for a scrollable container.
 *
 * - As long as the user is within `threshold` px of the bottom, new content
 *   keeps the view pinned to the bottom.
 * - If the user scrolls up past `threshold`, autoscroll pauses until they
 *   either reach the bottom again or call `scrollToBottom()` manually.
 */
export function useAutoScroll(
  container: Ref<HTMLElement | null>,
  threshold = 100
) {
  const isAtBottom = ref(true)
  let scrollHandler: (() => void) | null = null

  function distanceFromBottom(el: HTMLElement): number {
    return el.scrollHeight - el.scrollTop - el.clientHeight
  }

  function scrollToBottom(behavior: ScrollBehavior = 'auto') {
    const el = container.value
    if (!el) return
    el.scrollTo({ top: el.scrollHeight, behavior })
    isAtBottom.value = true
  }

  function maybeStick() {
    const el = container.value
    if (!el) return
    if (isAtBottom.value) {
      el.scrollTop = el.scrollHeight
    }
  }

  function attach() {
    const el = container.value
    if (!el) return
    scrollHandler = () => {
      isAtBottom.value = distanceFromBottom(el) <= threshold
    }
    el.addEventListener('scroll', scrollHandler, { passive: true })
  }

  function detach() {
    const el = container.value
    if (el && scrollHandler) el.removeEventListener('scroll', scrollHandler)
    scrollHandler = null
  }

  onBeforeUnmount(detach)

  return {
    isAtBottom,
    scrollToBottom,
    maybeStick,
    attach,
    detach,
  }
}
