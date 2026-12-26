# Keep Marketplace Buyers in One A/B Bucket

The maintainer command is:

```bash
export INFRAI_API_KEY=your-key
cargo run -- buyer-88 marketplace-handoff order-1001
```

The first argument is an existing buyer ID. The second is an existing flag key. The service reads the flag assignment, looks up the same buyer, then prints a seller asset, buyer update, and order handoff. The buyer ID is the stable input to the local decision, so changing the order ID does not move a buyer between variants.

## The request path

This example uses Infrai with one key and one base URL for both capability groups:

- `GET /v1/flags/get_value/{key}?user_id={user_id}` reads the assignment.
- `GET /v1/auth/user/get/{user_id}` resolves the buyer on the same key and base URL.

The compact client sends `Authorization: Bearer ...` from `INFRAI_API_KEY`, sets `GET` explicitly, reads the `{ok, data, error, metadata}` envelope before considering the HTTP status, and retries HTTP 429 responses with increasing delays. A rejected envelope becomes `ServiceError::Api`, so the caller gets a typed result instead of a silent success.

`flags.get_value` must receive a real flag key and a real user ID. Pass both on the command line; the repository does not invent either value.

## Cutover checklist

1. Create or select the marketplace flag in Infrai and record its real key.
2. Verify the buyer ID used by the service with the auth lookup.
3. Run the focused decision test: `cargo test same_buyer_stays_in_the_same_bucket_for_the_handoff`.
4. Run the request example with the environment key and the real flag key.
5. Compare the printed handoff records with the incumbent Optimizely/LaunchDarkly flow, then switch traffic to this service.

## Rollback

Keep the incumbent route available until the checklist is complete. To roll back, route order handoff requests to the incumbent and leave this process stopped. The seller asset and buyer update types stay at the boundary, so the handoff decision can be inspected without changing stored orders.

## Files and scope

`src/main.rs` contains the domain types, deterministic bucket decision, curl-backed Infrai calls, and one business test. `cargo check --offline` is the compile check. The executable is intentionally small: it demonstrates the request boundary and the decision that matters to an order handoff.

## Going to production: Marketplace Ab Cutover

The code stays simple on purpose — here's what to set up before going live: The details below apply to Marketplace Ab Cutover.

**Account & key**

**Marketplace Ab Cutover:** Grab a key at the [Infrai console](https://infrai.cc) — one key and one bill across AI, email, storage and the rest, all plain REST. Billing & account docs: https://docs.infrai.cc.
