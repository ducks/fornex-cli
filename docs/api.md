# Fornex API evidence

Source: [Fornex Public API v2.3.28](https://ru.fornex.com/api/), indexed official
OpenAPI documentation inspected 2026-11-27. Examples name `https://fornex.com/api`.
The client uses this fixed origin, not the documentation's Russian-language host.
Authentication: `Authorization: Api-Key <key>`. No scopes or expiry inferred.

Direct documentation retrieval and terms page access encountered 403/browser
challenges. No challenges were bypassed or API probes made. The indexed
[terms](https://fornex.com/tos/) and [FAQ](https://fornex.com/help/faq/) were
consulted; the latter describes an API for service automation. No claim is made
about account-specific contractual permissions or unpublished API restrictions.

## Implemented operations

All paths below are relative to `/api`. All require the above API-key header.
GETs have no intended remote mutation. Selected output fields only are retained.

| Purpose | Method/path | Request | Exported schema |
|---|---|---|---|
| Verify key/account | GET `/account/info` | none | name, optional email |
| Balance | GET `/account/balance` | none | numeric balance, currency |
| VPS catalog | GET `/plans/vps` | none | id, name, cpu_count, ram, disk, bandwidth, numeric price |
| Locations | GET `/orders/vps/locations/` | none | value, label, location_os_types, optional disabled flags |
| OS templates | GET `/orders/vps/templates/` | none | id, name, os, optional panel/arch/minimum resources |
| SSH keys | GET `/ssh_keys/` | none | id, title, public key |
| Order list | GET `/orders/` | page, page_size=100 | count, results; next retained internally only for has_more |
| Order detail | GET `/orders/{id}/` | validated NN-NNN ID | id, name, tariff, status, nullable hostname/IPs, cost_month |
| Power status | GET `/vps/{id}/status/` | validated NN-NNN ID | status string |
| Purchase VPS | POST `/orders/vps/` | name (1–25 chars), tariff, template, location, term, ssh_keys | order_id |
| Request permission | POST `/tickets/ticket/` | fixed subject and message; default priority | id, status |

Purchase charges the account balance. Official docs state support must enable
API creation first. Supported terms: 1/3/6/12 months. The client requires explicit
SSH keys because the docs say dashboard-default keys are not implicitly installed.
Ticket creation sends an external message, not a permission toggle. The wording
explicitly asks support not to create/purchase a VPS on the user's behalf.

Catalog prices have no currency field or verified final-total semantics in the
retrieved schema. No exact quotation endpoint or price-cap/idempotency parameter
was found. The CLI accepts an operator-transcribed provider quote with reference
and expiry, checks its correspondence with the exact request, and displays the
limits before confirmation. It never calculates an authoritative quote.

## Evidence status

- Static: indexed official documentation above, read 2026-11-27. Not a fresh
  authenticated response and not proof the service accepts these requests today.
- Mock-tested: typed read fixtures, exact Api-Key/header/path/body construction,
  pagination, secret-field omission, create/ticket response whitelists, validation,
  redirects, invalid/oversize bodies, non-retry behavior on HTTP failures.
- CLI/local-tested: dry-run and ticket preview without keyring or network,
  noninteractive credential refusal, required mutation inputs, exact quote/expiry
  checks, durable private journals and refusal to overwrite attempts.
- Live-verified: none. No credentials read, keyring queried, tickets sent, or
  servers ordered during development.

HTTP statuses in tests are defensive synthetic cases, not observed provider
errors. Unknown: live schema drift, rate limits, taxes, currency/term discounts,
location/template compatibility, account API permissions, error semantics and
idempotency. Error bodies are suppressed. Any submitted mutation failure is
conservatively reported as potentially ambiguous; reconcile before resubmitting.
