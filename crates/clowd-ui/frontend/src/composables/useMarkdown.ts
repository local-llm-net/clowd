import MarkdownIt from 'markdown-it'
import linkAttributes from 'markdown-it-link-attributes'
import DOMPurify from 'dompurify'
import { codeToHtml, type BundledLanguage } from 'shiki'

const SHIKI_THEME = 'github-dark-dimmed'

const SUPPORTED: ReadonlySet<string> = new Set<BundledLanguage>([
  'bash',
  'c',
  'cpp',
  'css',
  'diff',
  'go',
  'html',
  'java',
  'javascript',
  'json',
  'jsx',
  'kotlin',
  'lua',
  'markdown',
  'php',
  'python',
  'ruby',
  'rust',
  'shell',
  'sql',
  'svelte',
  'swift',
  'toml',
  'tsx',
  'typescript',
  'vue',
  'xml',
  'yaml',
] as BundledLanguage[])

const ALIASES: Record<string, BundledLanguage> = {
  js: 'javascript',
  ts: 'typescript',
  py: 'python',
  rb: 'ruby',
  rs: 'rust',
  sh: 'bash',
  zsh: 'bash',
  md: 'markdown',
  yml: 'yaml',
}

function normalizeLang(lang: string | undefined): BundledLanguage | null {
  if (!lang) return null
  const lower = lang.toLowerCase()
  if (lower in ALIASES) return ALIASES[lower]
  return SUPPORTED.has(lower) ? (lower as BundledLanguage) : null
}

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;')
}

// Highlight cache keyed by `${lang}:${hash}` — streaming may call render many
// times for the same partial content. shiki is expensive enough to justify it.
const highlightCache = new Map<string, string>()
const CACHE_LIMIT = 200

function cacheGet(key: string): string | undefined {
  const v = highlightCache.get(key)
  if (v !== undefined) {
    // touch
    highlightCache.delete(key)
    highlightCache.set(key, v)
  }
  return v
}
function cacheSet(key: string, value: string) {
  if (highlightCache.size >= CACHE_LIMIT) {
    const first = highlightCache.keys().next().value
    if (first) highlightCache.delete(first)
  }
  highlightCache.set(key, value)
}

function hash(s: string): string {
  let h = 5381
  for (let i = 0; i < s.length; i++) h = ((h << 5) + h + s.charCodeAt(i)) >>> 0
  return h.toString(36)
}

const md = new MarkdownIt({
  html: false,
  linkify: true,
  breaks: true,
  typographer: true,
})

md.use(linkAttributes, {
  matcher(href: string) {
    return /^https?:\/\//.test(href)
  },
  attrs: {
    target: '_blank',
    rel: 'noopener noreferrer',
  },
})

// Pre-render fence as an unhighlighted skeleton; the async highlight pass
// upgrades it once shiki finishes. This keeps render() synchronous so the
// streaming hot path stays fast.
md.renderer.rules.fence = (tokens, idx) => {
  const token = tokens[idx]
  const info = (token.info || '').trim()
  const lang = info.split(/\s+/)[0] || ''
  const content = token.content || ''
  const langLabel = lang || 'text'
  return `<div class="cb-wrap" data-lang="${escapeHtml(lang)}"><div class="cb-head"><span class="cb-lang">${escapeHtml(
    langLabel
  )}</span><button class="cb-copy" type="button" data-cb-copy>Copy</button></div><pre class="cb-pre"><code data-cb-code data-cb-lang="${escapeHtml(
    lang
  )}">${escapeHtml(content)}</code></pre></div>`
}

const PURIFY_CONFIG = {
  ADD_ATTR: ['data-cb-copy', 'data-cb-code', 'data-cb-lang', 'target', 'rel'],
  FORBID_TAGS: ['script', 'iframe', 'object', 'embed', 'form'],
} as const

export function renderMarkdown(content: string): string {
  const raw = md.render(content)
  return DOMPurify.sanitize(raw, PURIFY_CONFIG as Record<string, unknown>) as unknown as string
}

/**
 * Walk the rendered DOM, find code blocks, and upgrade each with a shiki-
 * highlighted version. Called after Vue patches the v-html into the DOM.
 *
 * Safe to call repeatedly; idempotent once a block has been highlighted.
 */
export async function highlightCodeBlocks(root: HTMLElement): Promise<void> {
  const codes = root.querySelectorAll<HTMLElement>('code[data-cb-code]:not([data-cb-done])')
  for (const codeEl of Array.from(codes)) {
    const lang = normalizeLang(codeEl.dataset.cbLang || '')
    if (!lang) {
      codeEl.dataset.cbDone = '1'
      continue
    }
    const text = codeEl.textContent || ''
    const key = `${lang}:${hash(text)}`
    let html = cacheGet(key)
    if (!html) {
      try {
        html = await codeToHtml(text, { lang, theme: SHIKI_THEME })
        cacheSet(key, html)
      } catch {
        codeEl.dataset.cbDone = '1'
        continue
      }
    }
    // shiki returns <pre class="shiki ..."><code>...</code></pre>
    // Extract the inner <code> body to replace our placeholder.
    const tmp = document.createElement('div')
    tmp.innerHTML = html
    const inner = tmp.querySelector('code')
    if (inner) {
      codeEl.innerHTML = inner.innerHTML
      const shikiPre = tmp.querySelector('pre')
      if (shikiPre && codeEl.parentElement) {
        codeEl.parentElement.style.background = shikiPre.style.background || ''
      }
    }
    codeEl.dataset.cbDone = '1'
  }
}

/**
 * Attach copy-to-clipboard handlers to any `[data-cb-copy]` buttons inside
 * `root`. Idempotent.
 */
export function attachCopyHandlers(root: HTMLElement): void {
  const buttons = root.querySelectorAll<HTMLButtonElement>('button[data-cb-copy]:not([data-cb-bound])')
  for (const btn of Array.from(buttons)) {
    btn.dataset.cbBound = '1'
    btn.addEventListener('click', () => {
      const wrap = btn.closest('.cb-wrap')
      const code = wrap?.querySelector<HTMLElement>('code[data-cb-code]')
      const text = code?.textContent || ''
      navigator.clipboard.writeText(text).then(() => {
        const original = btn.textContent
        btn.textContent = 'Copied'
        btn.classList.add('cb-copied')
        setTimeout(() => {
          btn.textContent = original
          btn.classList.remove('cb-copied')
        }, 1500)
      })
    })
  }
}
