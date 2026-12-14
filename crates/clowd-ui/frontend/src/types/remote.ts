import type { RemoteSettings } from './settings'

// Mirrors RemoteAccessStatus in src/remote.rs.

export interface LanAddress {
  interface: string
  ip: string
}

export interface TailscaleStatus {
  cliAvailable: boolean
  source: 'cli' | 'interface' | 'none'
  backendState: string | null
  running: boolean
  ipv4: string | null
  ipv6: string | null
  dnsName: string | null
  httpsAvailable: boolean
  error: string | null
}

export type ServeState =
  | { state: 'off' }
  | { state: 'ours' }
  | { state: 'conflict'; detail: string }
  | { state: 'unavailable'; detail: string }

export interface MdnsStatus {
  active: boolean
  instance: string | null
  error: string | null
}

export interface RemoteAccessStatus {
  settings: RemoteSettings
  token: string
  displayName: string
  port: number
  serverRunning: boolean
  listeningOn: string[]
  lanAddresses: LanAddress[]
  tailscale: TailscaleStatus
  serve: ServeState | null
  serveError: string | null
  httpsUrl: string | null
  urls: string[]
  pairingUri: string | null
  qrCode: string | null
  mdns: MdnsStatus
  warnings: string[]
}
