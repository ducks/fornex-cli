# Agent guidance

Use feature branches and merge with --no-ff. Do not publish without permission.
Keep the API crate independent of prompts, keyrings, and terminal rendering.

Read docs/api.md before adding an operation. Record discovery source, method,
path, auth, schemas, side effects, and evidence. Distinguish historical/static,
mock-tested, and live-verified evidence; a passing mock is not live proof.
Do not expose nonfunctional service commands or assume the bearer transport
matches the provider. Review terms before automated discovery requests.

Never print, commit, or pass credentials through arguments. Use hidden local
input and Secret Service. Do not expose raw response bodies, signed URLs, or
underlying HTTP errors that can contain tokens. No arbitrary runtime API URLs.

Inspect current state before mutations. Confirm the exact target and effects;
financial operations need an authoritative quote and explicit confirmation.
Persist necessary recovery state before submission and retain it if the outcome
is ambiguous. Never automatically retry an ambiguous mutation; reconcile first.
Dry-run must not mutate or invent a successful outcome or authoritative price.

Run cargo test, fmt, and Clippy. Tests must use only synthetic fixtures and
loopback servers. Live checks require authorized local credentials. No tests
may purchase, send messages, edit DNS, or access real accounts.
