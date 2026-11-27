# Architecture and decisions

The API library owns service protocol and typed results. It has no terminal,
keyring, or configuration-file dependencies. The CLI owns prompts, credentials,
rendering, and the versioned JSON envelope. No dependency on cli-anything is
needed at runtime or for development after generation.

## Initial decisions

- Fixed API origins and TLS verification. Internal HTTP GET helper refuses
  redirects, caps bodies at 1 MiB, and has a 30-second timeout. Errors suppress
  provider bodies and URLs. Rate limits stop without automatic retries.
- No provider methods until evidence and tests exist. The bearer option is
  illustrative transport scaffolding; actual authentication must be verified.
- Whitelisted typed output. Provider fields may contain credentials even on
  successful responses; do not export unfiltered serde_json::Value objects.
- Linux Secret Service through secret-tool. Secret data travels over stdin,
  never command arguments. No plaintext fallback or background refresh.
- No global log subscriber. Introduce logging only with deliberate redaction.
- Local info and credential-storage commands are functional, but neither
  establishes a provider session. Implement service-specific validation later.
- No shared retry/transaction abstraction. Mutation confirmation, recovery,
  idempotency and reconciliation depend on actual provider semantics.

Append short dated decisions as the service implementation develops.
