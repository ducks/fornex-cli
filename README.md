# fornex-cli

Unofficial Rust CLI for Fornex, generated with `~/dev/cli-anything` and extended
with typed public-API operations. No runtime dependency on the generator.

## Install and authenticate

```sh
cargo install --path crates/fornex-cli --locked --offline
fornex-cli auth login
fornex-cli auth status
```

Create a Fornex API key in your account first. Login prompts privately, verifies
it with `GET /api/account/info`, then saves it in Linux Secret Service. Install
libsecret (`secret-tool`) and unlock your desktop keyring. One account profile is
supported. There is no plaintext fallback or token argument. `auth logout`
removes the local key only. `credentials set` stores a key without verification.

## Inspect the account and choose a server

```sh
fornex-cli account info
fornex-cli account balance
fornex-cli vps plans
fornex-cli vps locations
fornex-cli vps templates
fornex-cli ssh-keys
fornex-cli vps list --page 1 --json
fornex-cli vps show 34-1234
fornex-cli vps status 34-1234
```

IDs above and below are examples; select actual IDs from your account.
`vps list` uses the general orders API and includes all service types. It shows
one page of up to 100 orders with `has_more`; use `--page` for further pages.
No provider pagination URL is followed or exported. Public SSH keys may be
registered through the dashboard; this version lists them but does not upload.

All commands accept `--json`, producing `{schema_version:1, kind, data}`.
Default output is readable, pretty-printed JSON. Diagnostics go to stderr.

## Start, stop, and reboot a VPS

Preview an operation locally; previews do not read credentials or contact Fornex:

```sh
fornex-cli vps start 34-1234 --dry-run
fornex-cli vps stop 34-1234 --dry-run
fornex-cli vps reboot 34-1234 --dry-run
```

Omitting both `--dry-run` and `--execute` also previews. To submit:

```sh
fornex-cli vps reboot 34-1234 --execute --journal ~/fornex-reboot-34-1234.jsonl
```

The CLI reads order details and power status, displays the target and effect,
and requires the exact confirmation `REBOOT 34-1234` (or `START` / `STOP`).
Stop and reboot interrupt running services. Reboot uses Fornex's `restart`
endpoint. There is no hard-reset command.

A private recovery journal is persisted before submission. The result contains
the provider's job ID, time, completion flag, state, and action. Acceptance is
not proof of completion; check `fornex-cli vps status 34-1234` afterward.
An error job exits unsuccessfully. After a timeout or other ambiguous failure,
inspect VPS status and the journal before retrying. Commands do not retry or
poll automatically. Each execution needs a new journal path.

## Request API provisioning permission

Fornex documents VPS API creation as disabled by default. Support must enable
it; ordering uses the account balance. This command prepares the support ticket:

```sh
fornex-cli vps request-permission
```

To send it, review the displayed account and full message and type the requested
confirmation. Use a new journal path outside the repository:

```sh
fornex-cli vps request-permission --send --journal ~/fornex-permission.jsonl
```

A submitted ticket is not permission granted. Wait for Fornex support to confirm.
This command never purchases a server. A preview neither reads credentials nor
contacts Fornex.

## Create a VPS

First preview the exact request locally (no network, keyring, or purchase):

```sh
fornex-cli vps create --name beanledger --tariff 1 --template 2 \
  --location DE --ssh-keys 3 --term 1 --dry-run
```

This version supports preset tariffs with OS templates, explicit SSH key IDs,
and terms of 1, 3, 6, or 12 months. It does not expose custom configuration,
paid add-ons, snapshots, apps, or cancellation.

The documented API provides catalog prices but no verified exact checkout quote
or server-enforced maximum charge. **Do not treat a catalog price as a final
quote.** Obtain an exact quote for your selection from Fornex checkout or support.
Transcribe it into a local JSON file outside the repository:

```json
{
  "request": {
    "name": "beanledger",
    "tariff": 1,
    "template": 2,
    "location": "DE",
    "term": 1,
    "ssh_keys": [3]
  },
  "total": "18.00",
  "currency": "EUR",
  "reference": "Replace with the Fornex checkout/support quote reference",
  "expires_at_unix": 0
}
```

The example deliberately expires immediately. Fill in the real total, currency,
provider reference, and validity deadline (Unix seconds); never fabricate a quote
or expiry. The CLI validates shape, expiry, and exact request equality, but cannot
authenticate the quote or guarantee that Fornex will charge this amount. If Fornex
cannot supply an applicable quote, purchase through its checkout instead.

```sh
fornex-cli vps create --name beanledger --tariff 1 --template 2 \
  --location DE --ssh-keys 3 --term 1 --execute \
  --quote ~/fornex-quote.json --journal ~/fornex-create.jsonl
```

Before prompting, the CLI checks the account, balance/currency, catalog IDs,
registered SSH keys, and existing order names. Catalog membership is not proof
of compatibility, stock, or provisioning permission; Fornex remains authoritative.
After reviewing everything, type `BUY beanledger TOTAL CURRENCY` exactly as shown.
There is no `--yes`; purchases require an interactive terminal.

Both mutation commands persist a mode-0600 journal before the POST and append
the returned ID after acceptance. Existing journals are never overwritten.
A timeout, HTTP error, invalid response, or interrupted process can leave an
uncertain result: inspect the journal and Fornex dashboard/orders before retrying.
Do not choose another journal merely to bypass an uncertain attempt. No automatic
mutation retries, idempotency guarantees, or background polling are provided.

## Verification and limits

Protocol implementation is based on the public documentation indexed on
2026-11-27. Direct documentation downloads met a browser challenge. No challenge
bypass, account access, purchase, or support message was performed during development.
All verification uses synthetic loopback servers and local CLI tests. **This has
not been live-verified against Fornex.** See [endpoint evidence](docs/api.md).

Transport uses TLS, a fixed `https://fornex.com` origin from official API examples,
no redirects, 30-second timeouts, bounded response bodies, and sanitized errors.
It does not fall back to other hosts if the provider challenges or redirects it.
Only selected typed response fields are exported; credentials and raw error bodies
are never printed. Journals contain account metadata, not API keys; keep them private.

```sh
cargo test --workspace --locked --offline
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
nix build
```

Tests need permission to bind loopback ports. Nix packaging is inherited from the
generator; Cargo build/test/lint are the locally verified path. Original template
code is MIT licensed; its notice is retained.
