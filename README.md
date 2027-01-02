# sonarr-rs

A series automation server written in Rust, inspired by Sonarr. The project is
MIT licensed and starts with a small, testable core: series and season
monitoring, a SQLite database, and a versioned HTTP API.

The public API targets **Sonarr v3 compatibility** under `/api/v3`.
Implemented so far:

- `GET /api/v3/system/status` (Sonarr `SystemResource` shape)
- `GET /api/v3/series` (optional `tvdbId` filter) and `POST /api/v3/series`
- `GET /api/v3/series/{id}`, `PUT /api/v3/series/{id}`, `DELETE /api/v3/series/{id}`
- `GET /api/v3/indexer`, `POST /api/v3/indexer`, `GET /api/v3/indexer/schema`, `POST /api/v3/indexer/test`
- `GET /api/v3/indexer/{id}`, `PUT /api/v3/indexer/{id}`, `DELETE /api/v3/indexer/{id}`
- `GET /api/v3/queue` (empty Sonarr paging envelope)
- Sonarr v3 style `SeriesResource` responses, season monitoring, and validation failure arrays

First-run setup and session auth are sonarr-rs extensions under
`/api/v3/auth`: `status`, `setup`, `login`, `logout`, and `me`. All other
`/api/v3` routes require either a session cookie or an `X-Api-Key` header.
On a fresh database, call `POST /api/v3/auth/setup` once to create the first
user. The API key is generated on first use and logged.

## Status

Implemented:

- Axum HTTP server with tracing and authentication middleware
- SQLite storage with migrations
- Sonarr v3-compatible series CRUD with `SeriesResource`, season monitoring,
  validation arrays, 201/202 status codes, and `Location` headers
- Provider-style indexer CRUD for Newznab/Torznab with schema templates, test
  endpoint, `?forceSave=true` support, and masked secret fields (secret-like
  names, including `_`/`-` variants, with any non-empty value)
- System status resource compatible with Sonarr v3
- Empty queue paging envelope
- Session-cookie and API-key authentication with first-run setup
- Integration tests covering the API

Planned:

- Series metadata lookup and refresh (TVDB/SkyHook-compatible provider)
- More Sonarr v3 resources: `rootfolder`, `qualityprofile`, `languageprofile`, `tag`, `history`, `command`
- Download clients
- Import pipeline and file organization
- Quality profiles, naming configuration, and scheduler/task queue

## Run

```bash
cargo run
```

Defaults:

- Listen: `0.0.0.0:8989`
- Database: `sqlite://data/sonarr-rs.db?mode=rwc`

Environment:

| Variable | Default |
|---|---|
| `SONARR_RS_HOST` | `0.0.0.0` |
| `SONARR_RS_PORT` | `8989` |
| `SONARR_RS_DATABASE_URL` | `sqlite://data/sonarr-rs.db?mode=rwc` |
| `SONARR_RS_API_KEY` | generated on first use and stored in the database |
| `SONARR_RS_SECURE_COOKIES` | `false` (set `true` behind HTTPS) |

## API

```text
GET    /health

POST   /api/v3/auth/setup
POST   /api/v3/auth/login
POST   /api/v3/auth/logout
GET    /api/v3/auth/status
GET    /api/v3/auth/me

GET    /api/v3/system/status

GET    /api/v3/series
POST   /api/v3/series
GET    /api/v3/series/{id}
PUT    /api/v3/series/{id}
DELETE /api/v3/series/{id}

GET    /api/v3/indexer
POST   /api/v3/indexer
GET    /api/v3/indexer/schema
POST   /api/v3/indexer/test
GET    /api/v3/indexer/{id}
PUT    /api/v3/indexer/{id}
DELETE /api/v3/indexer/{id}

GET    /api/v3/queue
```

Example:

```bash
curl -X POST http://localhost:8989/api/v3/auth/setup \
  -H 'content-type: application/json' \
  -d '{"username":"admin","password":"a-long-password"}'

curl -X POST http://localhost:8989/api/v3/series \
  -H 'x-api-key: <key>' \
  -H 'content-type: application/json' \
  -d '{"tvdbId":73244,"title":"The Office","year":2005,"network":"NBC","runtime":22,"seasons":[{"seasonNumber":1,"monitored":true}]}'
```

## Database migrations and rollback

SQLx records applied migrations in `_sqlx_migrations`. Once a migration is
applied, an older binary that only embeds earlier migrations rejects the
database at startup under default SQLx validation. Before upgrading, stop the
server and take a verified backup of the SQLite database. To restore an earlier
binary, stop the server, restore the verified pre-upgrade backup, and start the
earlier binary. Because a snapshot can also restore sessions logged out after
the backup, invalidate sessions before starting the earlier binary if needed,
for example with `DELETE FROM sessions;`.

## Static musl build

```bash
rustup target add x86_64-unknown-linux-musl
MUSL_CC=/path/to/x86_64-linux-musl-gcc ./scripts/build-musl.sh
```

The result is a static-pie binary at
`target/x86_64-unknown-linux-musl/release/sonarr-rs`. On distributions with
`musl-tools`, `MUSL_CC=musl-gcc`.

## Test

```bash
cargo test
```

## Architecture

```text
HTTP (Axum)  ->  services  ->  repository traits  ->  SQLite implementation
```

- **API** handlers only translate HTTP to service calls and DTOs. They contain no SQL.
- **Services** hold domain rules: validation, sort titles, seasons, timestamps.
- **Repositories** are traits. `repositories/sqlite` is the SQLite implementation.
- **AppState** holds service objects, not a database pool.
- `bootstrap::sqlite_state` is the composition root that wires SQLite repositories into services.

## Layout

```text
src/
  api/             HTTP handlers, Sonarr v3 resources, request DTOs
  bootstrap.rs     composition root (SQLite state)
  config.rs        environment configuration
  db.rs            SQLite pool and migrations
  error.rs         API error and validation failure mapping
  models.rs        domain records and API-adjacent models
  repositories/    repository traits and SQLite implementation
  services/        auth, series, and indexer domain rules
  state.rs         shared application state
  lib.rs           router construction
  main.rs          process startup and graceful shutdown
migrations/        SQLx migrations
tests/             HTTP integration tests
```
