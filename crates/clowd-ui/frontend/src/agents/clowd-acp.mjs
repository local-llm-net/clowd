#!/usr/bin/env node
// Standalone ACP v1 agent. Node 22+, no packages. stdout is JSON-RPC only.
import { randomUUID } from 'node:crypto'
import { request } from 'node:http'
import { createInterface } from 'node:readline'

const base = process.env.CLOWD_API_BASE ?? 'http://127.0.0.1:11435/v1'
if (!/^http:\/\/(?:127\.0\.0\.1|\[::1\])(?::\d{1,5})?\/v1\/?$/.test(base)) {
  console.error('CLOWD_API_BASE must be an HTTP loopback URL ending in /v1.')
  process.exit(1)
}
const endpoint = new URL(base.replace(/\/$/, '') + '/chat/completions')
const sessions = new Map()
let initialized = false

function send(message) {
  process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...message }) + '\n')
}

function fail(id, code, message) {
  send({ id, error: { code, message } })
}

function promptText(blocks) {
  if (!Array.isArray(blocks)) return null
  const parts = []
  for (const block of blocks) {
    if (block?.type === 'text' && typeof block.text === 'string') {
      parts.push(block.text)
    } else if (block?.type === 'resource_link' && typeof block.uri === 'string') {
      parts.push(`[Reference only; contents unavailable: ${block.uri}]`)
    } else return null
  }
  return parts.join('\n')
}

// Direct loopback HTTP: never forward credentials to a redirect or proxy.
function openStream(messages, signal) {
  const headers = { 'Content-Type': 'application/json', Accept: 'text/event-stream' }
  if (process.env.CLOWD_API_KEY) headers.Authorization = `Bearer ${process.env.CLOWD_API_KEY}`
  return new Promise((resolve, reject) => {
    const req = request(endpoint, { method: 'POST', headers, signal }, resolve)
    req.on('error', reject)
    req.end(JSON.stringify({ model: 'clowd', stream: true, messages }))
  })
}

async function prompt(id, sessionId, session, text) {
  const controller = new AbortController()
  session.active = controller
  const messages = [...session.history, { role: 'user', content: text }]
  let response
  try {
    response = await openStream(messages, controller.signal)
    if (response.statusCode !== 200) {
      const hint = response.statusCode === 401 ? 'Check CLOWD_API_KEY.' : 'Check the server and loaded model.'
      return fail(id, -32000, `Clowd HTTP ${response.statusCode}. ${hint}`)
    }
    let answer = ''
    let reason
    // Clowd emits one JSON object per SSE data line, followed by [DONE].
    for await (const line of createInterface({ input: response, crlfDelay: Infinity })) {
      controller.signal.throwIfAborted()
      if (!line.startsWith('data:')) continue
      const data = line.slice(5).trimStart()
      if (data === '[DONE]' && reason) {
        session.history = [...messages, { role: 'assistant', content: answer }].slice(-32)
        return send({ id, result: { stopReason: reason } })
      }
      const event = JSON.parse(data)
      const choice = event.choices?.[0]
      if (!choice || event.error) throw new Error('Invalid stream')
      if (choice.finish_reason) reason = choice.finish_reason === 'length' ? 'max_tokens' : 'end_turn'
      const chunk = choice.delta?.content
      if (typeof chunk === 'string' && chunk) {
        answer += chunk
        send({ method: 'session/update', params: {
          sessionId, update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: chunk } },
        } })
      }
    }
    throw new Error('Incomplete stream')
  } catch {
    if (controller.signal.aborted) send({ id, result: { stopReason: 'cancelled' } })
    else fail(id, -32000, 'Clowd stream failed. Check the local API, model and context size.')
  } finally {
    response?.destroy()
    session.active = null
  }
}

function receive(line) {
  let rpc
  try { rpc = JSON.parse(line) } catch { return fail(null, -32700, 'Parse error') }
  if (rpc?.jsonrpc !== '2.0' || typeof rpc.method !== 'string') {
    return fail(null, -32600, 'Invalid request')
  }
  const { id, method, params } = rpc
  const sessionId = params?.sessionId
  const session = sessions.get(sessionId)
  if (id === undefined) {
    if (method === 'session/cancel') session?.active?.abort()
    return
  }
  if (method === 'initialize') {
    if (!Number.isInteger(params?.protocolVersion)) return fail(id, -32602, 'Missing protocol version')
    initialized = true
    return send({ id, result: {
      protocolVersion: 1,
      agentInfo: { name: 'clowd', title: 'Clowd', version: '0.2.0' },
      agentCapabilities: { sessionCapabilities: { close: {} } },
      authMethods: [],
    } })
  }
  if (!initialized) return fail(id, -32600, 'Initialize first')
  if (method === 'session/new') {
    if (sessions.size >= 32) return fail(id, -32000, 'Close an existing session first.')
    const key = randomUUID()
    sessions.set(key, { history: [], active: null })
    return send({ id, result: { sessionId: key } })
  }
  if (!['session/prompt', 'session/close'].includes(method)) return fail(id, -32601, 'Method not found')
  if (!session) return fail(id, -32602, 'Unknown session')
  if (method === 'session/close') {
    session.active?.abort()
    sessions.delete(sessionId)
    return send({ id, result: {} })
  }
  if (session.active) return fail(id, -32000, 'Prompt already running')
  const text = promptText(params.prompt)
  if (!text?.trim()) return fail(id, -32602, 'Send text or resource links only.')
  void prompt(id, sessionId, session, text)
}

const input = createInterface({ input: process.stdin, crlfDelay: Infinity })
input.on('line', receive)
input.on('close', () => {
  for (const session of sessions.values()) session.active?.abort()
})
