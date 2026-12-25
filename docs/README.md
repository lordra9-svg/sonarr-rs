# sonarr-rs docs

- `../README.md`: setup, configuration, API overview, migrations, and architecture.
- API base path: `/api/v3`.
- Resource conventions follow Sonarr v3 JSON shapes (`camelCase`, `SeriesResource`, validation arrays).
- Current scope: authentication, system status, series CRUD with season monitoring, and empty queue paging.
- Planned next: metadata lookup/refresh provider, root folders and profiles, indexers/download clients, import pipeline, command queue.
