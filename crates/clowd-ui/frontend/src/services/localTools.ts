// Accept only a boolean for authentication: exported examples never need a token.
export function toolExamples(baseURL: string, auth: boolean, context: number, maxTokens: number) {
  const apiKey = auth ? '{env:CLOWD_API_KEY}' : 'not-needed'
  context = Math.max(512, Math.min(262144, context))
  const output = Math.max(1, Math.min(maxTokens, Math.floor(context / 2)))
  const opencode = {
    $schema: 'https://opencode.ai/config.json',
    providers: {
      clowd: {
        name: 'Clowd',
        package: '@opencode/ai/providers/openai-compatible',
        settings: { baseURL, apiKey },
        models: {
          clowd: {
            name: 'Clowd · loaded model',
            capabilities: { tools: false },
            limit: { context, output },
          },
        },
      },
    },
  }
  const headers = auth ? ' -Headers @{Authorization = "Bearer $env:CLOWD_API_KEY"}' : ''
  return {
    OpenCode: JSON.stringify(opencode, null, 2),
    ACP: JSON.stringify({
      agent_servers: {
        Clowd: {
          type: 'custom',
          command: 'node',
          args: ['C:/path/to/clowd-acp.mjs'],
          env: { CLOWD_API_BASE: baseURL },
        },
      },
    }, null, 2),
    'Continue (VS Code)': [
      'models:',
      '  - name: Clowd',
      '    provider: openai',
      '    model: clowd',
      `    apiBase: ${JSON.stringify(baseURL)}`,
      `    apiKey: ${auth ? '${{ secrets.CLOWD_API_KEY }}' : 'not-needed'}`,
      '    roles: [chat]',
    ].join('\n'),
    PowerShell: [
      '$body = @{model = "clowd"; messages = @(@{role = "user"; content = "Hello!"})} | ConvertTo-Json -Depth 4',
      `$reply = Invoke-RestMethod -Method Post -Uri '${baseURL.replace(/'/g, "''")}/chat/completions'${headers} -ContentType 'application/json' -Body $body`,
      '$reply.choices[0].message.content',
    ].join('\n'),
    'OpenAI-compatible': `Base URL: ${baseURL}\nModel: clowd\nAPI key: ${auth ? 'Use your Clowd bearer token' : 'not-needed'}`,
  }
}
