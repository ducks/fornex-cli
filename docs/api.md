# API inventory

No provider endpoints have been discovered or verified. The reserved origin
in the source is deliberately nonfunctional and is not an endpoint lead.

## Endpoint records

Add one record per operation using the following fields. Keep authentication
values and raw private captures out of this file and the repository.

| Field | Evidence to record |
| --- | --- |
| Operation | User-facing purpose |
| Method and path | Exact observed HTTP method, path, version, region |
| Authentication | Scheme, scopes, MFA/session requirements; never values |
| Request | Headers, query/body fields, types, constraints |
| Response | Whitelisted schema, nullable fields, pagination, units |
| Errors | Observed status codes and sanitized error shapes |
| Side effects | Reads, creates, sends, charges, session changes |
| Source | Exact documentation, frontend asset, or reference URL |
| Historical/static | Date and source; does not imply it still works |
| Mock-tested | Tests/fixtures and assumptions; not live evidence |
| Live-verified | Date, method, scope and limitations; no account details |
| Uncertainty | Unknown fields, lifetimes, limits and blockers |

Verification dimensions can coexist: an endpoint may be statically discovered
and mocked but never live-verified. Record partial verification precisely.

## Authentication and compatibility

Unknown: provider origins, API versions, authentication, session rotation,
rate limits, and provider terms. Do not infer them from the generic template.
There are no implemented provider mutations or claims of successful login.

## Discovery log

No discovery performed yet. Add dated entries as evidence becomes available.
