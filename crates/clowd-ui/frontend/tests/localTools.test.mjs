// node --experimental-strip-types --test tests/localTools.test.mjs (Node 22.12+)
import assert from 'node:assert/strict'
import test from 'node:test'
import { toolExamples } from '../src/services/localTools.ts'

test('OpenCode uses the selected endpoint, loaded-model alias and saved limits', () => {
  const url = 'http://[::1]:14001/v1'
  const examples = toolExamples(url, false, 8192, 2048)
  for (const text of Object.values(examples)) assert.ok(text.includes(url))
  const config = JSON.parse(examples.OpenCode)
  assert.equal(config.model, undefined)
  const provider = config.providers.clowd
  assert.equal(provider.package, '@opencode/ai/providers/openai-compatible')
  assert.deepEqual(provider.settings, { baseURL: url, apiKey: 'not-needed' })
  assert.deepEqual(provider.models.clowd.limit, { context: 8192, output: 2048 })
  assert.equal(provider.models.clowd.capabilities.tools, false)
  assert.doesNotMatch(examples.PowerShell, /Authorization/)
})

test('authenticated clients use secret references, leaving room for the prompt', () => {
  const examples = toolExamples('http://127.0.0.1:11435/v1', true, 4096, 8192)
  const provider = JSON.parse(examples.OpenCode).providers.clowd
  assert.equal(provider.settings.apiKey, '{env:CLOWD_API_KEY}')
  assert.equal(provider.models.clowd.limit.output, 2048)
  assert.match(examples.PowerShell, /Bearer \$env:CLOWD_API_KEY/)
  assert.match(examples['Continue (VS Code)'], /secrets\.CLOWD_API_KEY/)
  const agent = JSON.parse(examples.ACP).agent_servers.Clowd
  assert.equal(agent.type, 'custom')
  assert.deepEqual(agent.env, { CLOWD_API_BASE: 'http://127.0.0.1:11435/v1' })
})
