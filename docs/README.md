# sonarr-rs docs

- `../README.md`: setup, configuration, API overview, migrations, and architecture.
- API base path: `/api/v3`.
- Resource conventions follow Sonarr v3 JSON shapes (`camelCase`, `SeriesResource`, `IndexerResource`, validation arrays).
- Current scope: authentication, system status, series CRUD with season monitoring, provider-style indexer CRUD (Newznab/Torznab schema and test endpoints), and empty queue paging.
- Planned next: metadata lookup/refresh provider, root folders and profiles, download clients, import pipeline, command queue.
