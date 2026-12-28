import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { createServer } from 'node:http'
import { createInterface } from 'node:readline'
import test from 'node:test'
import { fileURLToPath } from 'node:url'

const script = fileURLToPath(new URL('../src/agents/clowd-acp.mjs', import.meta.url))

function start(base) {
  return spawn(process.execPath, [script], {
    env: { ...process.env, CLOWD_API_BASE: base, CLOWD_API_KEY: 'test-only' },
  })
}

test('reject non-loopback endpoints before accepting input', { timeout: 5000 }, async () => {
  const child = start('http://example.org/v1')
  child.stdin.end()
  assert.equal((await once(child, 'exit'))[0], 1)
})

test('ACP stdio: stream, isolate sessions, cancel, recover and close', { timeout: 10000 }, async t => {
  const turns = []
  const server = createServer(async (req, res) => {
    assert.equal(req.url, '/v1/chat/completions')
    assert.equal(req.headers.authorization, 'Bearer test-only')
    let body = ''
    for await (const chunk of req) body += chunk
    const { messages, model, stream } = JSON.parse(body)
    assert.equal(model, 'clowd')
    assert.equal(stream, true)
    turns.push(messages)
    const text = messages.at(-1).content
    if (text === 'deny') return res.writeHead(401).end()
    res.writeHead(200, { 'content-type': 'text/event-stream' })
    res.write('data: {"choices":[{"delta":{"content":"Hi"}}]}\n\n')
    if (text === 'hold') return
    if (text === 'truncated') return res.end()
    if (text === 'limit') return res.end('data: {"choices":[{"finish_reason":"length"}]}\n\ndata: [DONE]\n\n')
    res.end('data: {"choices":[{"delta":{},"finish_reason":"stop"}]}\n\ndata: [DONE]\n\n')
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  const child = start(`http://127.0.0.1:${server.address().port}/v1`)
  t.after(() => {
    child.kill()
    server.close()
    server.closeAllConnections()
  })
  const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]()
  const read = async () => JSON.parse((await lines.next()).value)
  function send(id, method, params) {
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n')
  }
  function prompt(id, sessionId, text) {
    send(id, 'session/prompt', { sessionId, prompt: [{ type: 'text', text }] })
  }
  send(0, 'initialize', { protocolVersion: 2 })
  assert.equal((await read()).result.protocolVersion, 1)
  for (const id of [1, 2]) send(id, 'session/new', { cwd: process.cwd(), mcpServers: [] })
  const a = (await read()).result.sessionId
  const b = (await read()).result.sessionId
  prompt(3, a, 'first')
  assert.equal((await read()).params.update.content.text, 'Hi')
  assert.equal((await read()).result.stopReason, 'end_turn')
  prompt(4, b, 'hold')
  assert.equal((await read()).params.sessionId, b)
  send(undefined, 'session/cancel', { sessionId: b })
  assert.deepEqual(await read(), { jsonrpc: '2.0', id: 4, result: { stopReason: 'cancelled' } })
  prompt(5, b, 'deny')
  assert.match((await read()).error.message, /CLOWD_API_KEY/)
  send(6, 'session/prompt', { sessionId: b, prompt: [{ type: 'resource_link', uri: 'file:///sample' }] })
  assert.equal((await read()).method, 'session/update')
  assert.equal((await read()).result.stopReason, 'end_turn')
  assert.equal(turns.at(-1).length, 1)
  assert.match(turns.at(-1)[0].content, /contents unavailable/)
  prompt(7, a, 'second')
  assert.equal((await read()).params.sessionId, a)
  assert.equal((await read()).result.stopReason, 'end_turn')
  assert.deepEqual(turns.at(-1).map(m => m.content), ['first', 'Hi', 'second'])
  send(8, 'session/close', { sessionId: a })
  assert.deepEqual((await read()).result, {})
  prompt(9, a, 'closed')
  assert.equal((await read()).error.code, -32602)
  prompt(10, b, 'truncated')
  assert.equal((await read()).method, 'session/update')
  assert.equal((await read()).error.code, -32000)
  prompt(11, b, 'limit')
  assert.equal((await read()).method, 'session/update')
  assert.equal((await read()).result.stopReason, 'max_tokens')
  assert.equal(turns.at(-1).length, 3)
  child.stdin.end()
  assert.equal((await once(child, 'exit'))[0], 0)
})
