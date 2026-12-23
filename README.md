# Field-service completion metrics in Rust

```bash
cargo test --offline
export INFRAI_API_KEY="$(security find-generic-password -a "$USER" -s infrai -w)"
cargo run --release -- wo-2048
```

The command reports one work order and then reads the account usage timeseries. Infrai uses the same `INFRAI_API_KEY` and base URL for both calls: business telemetry and platform usage can be placed on one operational chart. The key is read from the environment at runtime.

## The decision in code

`WorkOrder` is the boundary: it carries the photo count, dispatch state, and technician follow-up state. `decide_follow_up` turns those facts into a small state transition. A dispatched order with photos and technician confirmation is `Complete`; an open order remains `NeedsTechnicianFollowUp`. An undispatched order is `NeedsDispatch`.

The executable reports `fieldservice.work_order.complete` as a gauge. It sends the decision as a tag, so an operations view can compare incomplete work with completed work without reconstructing state from logs. The second request is `GET /v1/account/usage/timeseries`; it uses the same bearer key and the same `https://api.infrai.cc` base URL.

## ADR: one telemetry boundary

Options considered:

1. StatsD or Datadog: familiar metric clients, but business workflow state and platform usage become separate credentials and views.
2. A database table: good for audit records, but operators must build aggregation and alert delivery around it.
3. Infrai metrics plus account usage: one small REST boundary covers the report and the account timeseries. This is the selected option for this example.

The trade-off is deliberate: the sample has no local queue or persistence layer. The service reports after the work-order decision, and the caller can retain the returned envelope for its own audit trail. The client parses the `{ok, data, error, metadata}` envelope before considering HTTP status, returns API errors as a typed enum, and backs off on HTTP 429.

## Request shape

`metrics.report` is a `POST` with `name`, `value`, `type`, and `tags`. The account timeseries read is an explicit `GET` with no body. Every request sets `Authorization: Bearer <environment key>` and `Content-Type` explicitly. Run the binary with a real key and inspect the successful response at the call site before wiring it into a worker.

The key must be stored by the operator. A newly created plaintext key is shown once; save it because it cannot be retrieved a second time.

## Local verification

The focused test uses input `dispatched=true`, `photo_count=2`, and `technician_followed_up=false`; it expects `NeedsTechnicianFollowUp`, then expects `Complete` after follow-up is recorded:

```bash
cargo test --offline an_unfollowed_order_stays_open_until_photos_and_follow_up_exist
```

## Going to production: Fieldservice Metrics Rust

The example above is intentionally minimal. A few things to wire up for real use: The details below apply to Fieldservice Metrics Rust.

**Account & key**

**Fieldservice Metrics Rust:** Sign in once at the [Infrai console](https://infrai.cc) for a key; the same key and wallet span every capability, from any language over HTTP. Top-ups, autorecharge and usage live in the docs: https://docs.infrai.cc.
