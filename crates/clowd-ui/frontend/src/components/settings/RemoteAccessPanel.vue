<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useSettingsStore } from '@/stores/settings'
import { useToastStore } from '@/stores/toast'
import type { RemoteAccessStatus } from '@/types'
import ConfirmDialog from '@/components/ui/ConfirmDialog.vue'
import HelpIcon from '@/components/ui/HelpIcon.vue'

const settingsStore = useSettingsStore()
const toastStore = useToastStore()

const status = ref<RemoteAccessStatus | null>(null)
const busy = ref(false)
const serveBusy = ref(false)
const showToken = ref(false)
const confirmRegenerate = ref(false)
let pollHandle: ReturnType<typeof setInterval> | null = null

const remote = computed(() => status.value?.settings ?? settingsStore.data.remote)
const ts = computed(() => status.value?.tailscale ?? null)
const serveState = computed(() => status.value?.serve?.state ?? null)
const serveDetail = computed(() => {
  const s = status.value?.serve
  return s && (s.state === 'conflict' || s.state === 'unavailable') ? s.detail : null
})

const tailscaleSummary = computed(() => {
  const t = ts.value
  if (!t) return 'Checking…'
  if (t.running && t.source === 'cli') {
    return `Connected${t.dnsName ? ` as ${t.dnsName}` : ''}${t.ipv4 ? ` (${t.ipv4})` : ''}`
  }
  if (t.running) return `Tailscale address found: ${t.ipv4 ?? t.ipv6} (CLI not found)`
  if (t.cliAvailable) return `Installed, not connected${t.backendState ? ` (${t.backendState})` : ''}`
  return 'Not installed'
})

const maskedToken = computed(() => {
  const t = status.value?.token ?? ''
  if (!t) return '(none yet)'
  return showToken.value ? t : `${t.slice(0, 4)}${'•'.repeat(24)}`
})

function apply(s: RemoteAccessStatus) {
  status.value = s
  settingsStore.syncRemote(s.settings, s.token)
}

async function refresh() {
  try {
    apply(await invoke<RemoteAccessStatus>('get_remote_access_status'))
  } catch (e) {
    console.error('remote status failed', e)
  }
}

async function setRemote(patch: Partial<{ enabled: boolean; lan: boolean; tailscale: boolean }>) {
  const cur = remote.value
  busy.value = true
  try {
    apply(
      await invoke<RemoteAccessStatus>('set_remote_access', {
        enabled: patch.enabled ?? cur.enabled,
        lan: patch.lan ?? cur.lan,
        tailscale: patch.tailscale ?? cur.tailscale,
      })
    )
    if (patch.enabled === true) toastStore.success('Remote access is on')
    if (patch.enabled === false) toastStore.success('Remote access is off')
  } catch (e) {
    toastStore.error(`Remote access: ${errorText(e)}`)
    await refresh()
  } finally {
    busy.value = false
  }
}

async function regenerate() {
  confirmRegenerate.value = false
  busy.value = true
  try {
    apply(await invoke<RemoteAccessStatus>('regenerate_remote_token'))
    toastStore.success('New token: pair your devices again')
  } catch (e) {
    toastStore.error(`Could not regenerate: ${errorText(e)}`)
  } finally {
    busy.value = false
  }
}

async function setHttps(enabled: boolean) {
  serveBusy.value = true
  try {
    apply(await invoke<RemoteAccessStatus>('set_tailscale_https', { enabled }))
    toastStore.success(enabled ? 'Tailscale HTTPS is on' : 'Tailscale HTTPS mapping removed')
  } catch (e) {
    toastStore.error(errorText(e))
    await refresh()
  } finally {
    serveBusy.value = false
  }
}

function errorText(e: unknown): string {
  if (e && typeof e === 'object' && 'message' in e) return String((e as { message: unknown }).message)
  return String(e)
}

async function copy(text: string, what: string) {
  await navigator.clipboard.writeText(text)
  toastStore.success(`${what} copied`)
}

onMounted(() => {
  void refresh()
  pollHandle = setInterval(() => {
    if (!busy.value && !serveBusy.value) void refresh()
  }, 10000)
})
onUnmounted(() => {
  if (pollHandle) clearInterval(pollHandle)
})
</script>

<template>
  <div class="space-y-4">
    <!-- Master switch + warning -->
    <div class="card p-4 space-y-3">
      <div class="flex items-center justify-between">
        <div>
          <div class="font-medium flex items-center gap-2">
            Remote access
            <span class="px-1.5 py-0.5 rounded text-xxs font-semibold tracking-wide bg-warning/20 text-warning border border-warning/40">
              BETA
            </span>
            <span
              v-if="remote.enabled && status?.serverRunning"
              class="inline-flex items-center gap-1 text-xs text-success"
            >
              <span class="w-1.5 h-1.5 rounded-full bg-success"></span>
              on
            </span>
          </div>
          <div class="text-sm text-text-secondary">
            Use Clowd from the companion app on your phone, over your network or Tailscale.
          </div>
        </div>
        <button
          class="w-12 h-6 rounded-full transition-colors relative shrink-0"
          :class="remote.enabled ? 'bg-accent' : 'bg-bg-tertiary'"
          :disabled="busy"
          aria-label="Remote access"
          @click="setRemote({ enabled: !remote.enabled })"
        >
          <span
            class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
            :class="remote.enabled ? 'left-7' : 'left-1'"
          ></span>
        </button>
      </div>
      <div class="text-sm rounded-md border border-warning/40 bg-warning/10 px-3 py-2">
        Local-network traffic is not encrypted (HTTP). Use Tailscale for encrypted access, and only
        enable on networks you trust.
      </div>
      <div
        v-for="w in status?.warnings ?? []"
        :key="w"
        class="text-sm text-error"
      >
        {{ w }}
      </div>
    </div>

    <!-- Pairing -->
    <div v-if="remote.enabled" class="card p-4">
      <div class="font-medium mb-3">Pair your phone</div>
      <div v-if="status?.qrCode" class="flex flex-col md:flex-row gap-5">
        <img
          :src="status.qrCode"
          alt="Pairing QR code"
          class="w-56 h-56 rounded-md bg-white p-1 shrink-0 self-center md:self-start"
        />
        <div class="flex-1 min-w-0 space-y-3">
          <div class="text-sm text-text-secondary">
            Scan this code in the companion app, or copy the pairing link to it. The link contains
            your access token: share it only with your own devices.
          </div>
          <div>
            <div class="text-xs font-medium text-text-secondary mb-1">Pairing link</div>
            <div class="flex gap-2">
              <input
                :value="status.pairingUri ?? ''"
                readonly
                class="input flex-1 font-mono text-xs"
                @focus="($event.target as HTMLInputElement).select()"
              />
              <button class="btn-secondary text-sm" @click="copy(status.pairingUri ?? '', 'Pairing link')">
                Copy
              </button>
            </div>
          </div>
          <div>
            <div class="text-xs font-medium text-text-secondary mb-1">
              Addresses (tried in this order)
            </div>
            <ul class="space-y-1">
              <li
                v-for="u in status.urls"
                :key="u"
                class="flex items-center gap-2 text-sm"
              >
                <code class="flex-1 truncate px-2 py-1 rounded bg-bg-tertiary text-xs">{{ u }}</code>
                <span
                  class="text-xxs px-1.5 py-0.5 rounded"
                  :class="u.startsWith('https://') ? 'bg-success/20 text-success' : 'bg-bg-tertiary text-text-secondary'"
                >
                  {{ u.startsWith('https://') ? 'encrypted' : 'http' }}
                </span>
                <button class="btn-ghost text-xs px-2 py-1" @click="copy(u, 'Address')">Copy</button>
              </li>
            </ul>
          </div>
        </div>
      </div>
      <div v-else class="text-sm text-text-secondary">
        No reachable address yet. Turn on a connection mode below and check that this computer is
        connected to a network.
      </div>
    </div>

    <!-- Modes -->
    <div class="card p-4 space-y-4">
      <div class="font-medium">Connection modes</div>

      <label class="flex items-start gap-3 cursor-pointer">
        <input
          type="checkbox"
          class="mt-1"
          :checked="remote.lan"
          :disabled="busy"
          @change="setRemote({ lan: ($event.target as HTMLInputElement).checked })"
        />
        <div class="flex-1">
          <div class="font-medium text-sm flex items-center gap-2">
            Local network
            <HelpIcon text="Listens on all network interfaces (0.0.0.0) and announces itself over mDNS (_localllm._tcp) so the app can find it. Your phone must be on the same Wi-Fi." />
          </div>
          <div class="text-sm text-text-secondary">
            <template v-if="status && status.lanAddresses.length">
              Detected:
              <span v-for="(a, i) in status.lanAddresses" :key="a.ip">
                <code class="text-xs">{{ a.ip }}</code>
                <span class="text-xs"> ({{ a.interface }})</span><span v-if="i < status.lanAddresses.length - 1">, </span>
              </span>
            </template>
            <template v-else-if="status">No local network address detected.</template>
            <template v-else>Checking…</template>
          </div>
          <div v-if="remote.enabled && remote.lan && status" class="text-xs text-text-secondary mt-1">
            <template v-if="status.mdns.active">Discoverable on the network as “{{ status.displayName }}”.</template>
            <template v-else-if="status.mdns.error">mDNS: {{ status.mdns.error }}</template>
          </div>
        </div>
      </label>

      <label class="flex items-start gap-3 cursor-pointer">
        <input
          type="checkbox"
          class="mt-1"
          :checked="remote.tailscale"
          :disabled="busy"
          @change="setRemote({ tailscale: ($event.target as HTMLInputElement).checked })"
        />
        <div class="flex-1">
          <div class="font-medium text-sm flex items-center gap-2">
            Tailscale
            <HelpIcon text="Reach Clowd from anywhere on your tailnet. Traffic between your devices is encrypted by Tailscale (WireGuard). With Local network off, Clowd listens only on 127.0.0.1 and its Tailscale address." />
          </div>
          <div class="text-sm text-text-secondary">{{ tailscaleSummary }}</div>
          <div v-if="ts?.error" class="text-xs text-text-secondary mt-1">{{ ts.error }}</div>
        </div>
      </label>

      <!-- Tailscale HTTPS -->
      <div
        v-if="remote.tailscale && ts?.cliAvailable && ts?.running"
        class="ml-7 rounded-md border border-border p-3 space-y-2"
      >
        <div class="flex items-center justify-between gap-3">
          <div class="min-w-0">
            <div class="text-sm font-medium">Tailscale HTTPS</div>
            <div class="text-xs text-text-secondary">
              <template v-if="serveState === 'ours'">
                Serving <code>{{ status?.httpsUrl }}</code> → this Clowd (tailnet only, never public).
              </template>
              <template v-else-if="serveState === 'conflict'">{{ serveDetail }}</template>
              <template v-else-if="!ts.httpsAvailable">
                HTTPS certificates are not enabled for your tailnet (admin console → DNS).
              </template>
              <template v-else>
                A trusted https:// address for this computer via <code>tailscale serve</code>.
              </template>
            </div>
          </div>
          <button
            v-if="serveState === 'ours'"
            class="btn-secondary text-sm shrink-0"
            :disabled="serveBusy"
            @click="setHttps(false)"
          >
            {{ serveBusy ? 'Stopping…' : 'Stop' }}
          </button>
          <button
            v-else
            class="btn-secondary text-sm shrink-0"
            :disabled="serveBusy || !remote.enabled || serveState === 'conflict'"
            :title="!remote.enabled ? 'Turn on remote access first' : ''"
            @click="setHttps(true)"
          >
            {{ serveBusy ? 'Starting…' : 'Use Tailscale HTTPS (tailscale serve)' }}
          </button>
        </div>
        <div v-if="status?.serveError" class="text-xs text-error">{{ status.serveError }}</div>
      </div>
    </div>

    <!-- Token -->
    <div class="card p-4 space-y-2">
      <div class="flex items-center gap-2">
        <span class="font-medium">Access token</span>
        <HelpIcon text="Every request from the app carries this bearer token. It is the same token as Settings → API. Regenerating it signs out every paired device." />
      </div>
      <div class="flex gap-2 items-center">
        <code class="flex-1 px-3 py-2 rounded-md bg-bg-tertiary text-xs font-mono truncate">{{ maskedToken }}</code>
        <button
          class="btn-ghost text-sm"
          :disabled="!status?.token"
          @click="showToken = !showToken"
        >
          {{ showToken ? 'Hide' : 'Show' }}
        </button>
        <button
          class="btn-ghost text-sm"
          :disabled="!status?.token"
          @click="copy(status?.token ?? '', 'Token')"
        >
          Copy
        </button>
        <button class="btn-secondary text-sm" :disabled="busy" @click="confirmRegenerate = true">
          Regenerate
        </button>
      </div>
      <div v-if="status" class="text-xs text-text-secondary">
        <template v-if="status.serverRunning">
          API listening on {{ status.listeningOn.map((h) => `${h}:${status!.port}`).join(', ') }}
        </template>
        <template v-else>API server is not running.</template>
      </div>
    </div>

    <ConfirmDialog
      :open="confirmRegenerate"
      title="Regenerate token?"
      message="Paired phones and any API clients using the current token will stop working until you pair them again."
      confirm-label="Regenerate"
      danger
      @confirm="regenerate"
      @cancel="confirmRegenerate = false"
    />
  </div>
</template>
