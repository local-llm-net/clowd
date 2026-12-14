# Security Policy

## Supported versions

| Version | Supported |
| ------- | --------- |
| 0.2.x   | ✅        |
| < 0.2   | ❌        |

We patch security issues on the latest `0.x` minor release.

## Reporting a vulnerability

**Please don't open a public issue.** Email **contact@local-llm.net** with:

- A short description of the issue.
- Steps to reproduce, or a proof-of-concept.
- The affected version (run `clowd --version` or check the About dialog).
- Whether you'd like credit in the release notes.

We'll acknowledge within **3 business days** and aim to ship a fix within **30 days** for high-severity issues. We'll coordinate disclosure timing with you.

## Scope

In scope:

- The Clowd desktop app and bundled crates in this repository.
- The local HTTP API server when enabled.
- Tauri capability misconfigurations leading to filesystem or shell access.

Out of scope:

- Third-party MCP servers the user installs.
- Models the user downloads.
- Issues caused by intentionally weakening the default privacy/offline settings.
- Theoretical denial-of-service against a local-only API.

## Hardening defaults

Clowd ships with telemetry off, the API server off, offline mode on, and capabilities restricted to the app's data directory. If you find a default that's looser than this, please report it.
