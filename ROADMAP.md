# KData Roadmap

Full product roadmap from `v0.1.0` to `v1.0.0` and beyond.

## `v0.1.0` — Foundation + SQLite & PostgreSQL

- [x] Workspace setup (`kdata-core`, `kdata-app`, `xtask`, CI workflows, `dev.sh`, `AGENTS.md`)
- [x] Unified `DatabaseDriver` async trait and core models (`EngineKind`, `CellValue`, `QueryResult`, `SchemaNode`)
- [x] SQLite driver (`rusqlite` bundled, schema introspection, lazy pagination/sort/filter, query cancellation)
- [x] PostgreSQL driver (`tokio-postgres` + `rustls`, schema introspection, lazy pagination/sort/filter, `CancelToken`)
- [x] Connection URI parser (`postgres://`, `postgresql://`, `sqlite://`)
- [x] Encrypted credential vault (`klpod221-vault`: AES-256-GCM + OS Keychain / `.vault.key` fallback)
- [x] Local SQLite metadata store (connections, query history, settings)
- [x] GPUI Flat UI shell (Violet accent `#8b5cf6` / `#7c3aed`, TopBar, resizable Sidebar, Multi-Tab Workspace, StatusBar, Toast)
- [x] Connection Manager modal (engine selector, URI paste, SQLite file picker, Test Connection with version & latency)
- [x] Schema Explorer (`TreeView` with quick filter, tables, views, columns, indexes, foreign keys)
- [x] SQL Editor (`CodeEditor` SQL highlighting, `Ctrl+Enter`, Cancel Query, Messages tab)
- [x] Virtualized Data Grid (`DataTable` lazy/local modes, copy CSV/TSV/JSON/SQL INSERT)
- [x] Query History drawer & Settings modal (Appearance, Query defaults, About + Update Checker)

## `v0.2.0` — Full SQL Suite, SSH Tunnel & Safe Inline Editing

- [ ] MySQL / MariaDB driver (`mysql_async` + TLS)
- [ ] Microsoft SQL Server (MSSQL) driver (`tiberius` pure Rust TDS)
- [ ] Built-in SSH Tunnel (`russh`) with Password / Private Key + Passphrase stored in vault
- [ ] Extended SSL/TLS modes (`disable`, `prefer`, `require`, `verify-ca`, `verify-full`, custom CA/Cert)
- [ ] Production Safety Guard (environment color badges on tabs/status bar, strict Read-Only enforcement in `kdata-core`, confirmation for `DROP`/`TRUNCATE`/unscoped `UPDATE`/`DELETE`)
- [ ] Safe Inline Editing (staging edits, insert/duplicate/delete rows, Preview SQL, transactional Commit/Revert)
- [ ] Cell Inspector drawer (pretty JSON/JSONB, XML/Long Text, UUID, Timestamp timezone switcher, Hex/Base64 for BLOB/BYTEA)
- [ ] Foreign Key navigation (jump to referenced parent row)

## `v0.3.0` — NoSQL: Redis & MongoDB

- [ ] Redis driver (`redis`, Standalone & Cluster, TLS + SSH Tunnel)
- [ ] Redis Key Browser tree grouped by `:` using safe cursor-based `SCAN`
- [ ] Redis native editors (String/JSON, Hash, List, Set, Sorted Set, Stream, TTL editor, memory usage)
- [ ] Interactive Redis Console & Pub/Sub Monitor
- [ ] MongoDB driver (`mongodb` official driver)
- [ ] MongoDB Table view (auto-flattened), BSON Tree view, and Raw JSON view
- [ ] MongoDB Filter / Projection / Sort / Limit bar, Aggregation Pipeline Builder, Index Manager & `collStats`

## `v0.4.0` — Productivity, IntelliSense, Schema Tools & Import/Export

- [ ] Schema-aware SQL autocomplete popup (added to `klpod221-ui` `CodeEditor` for ecosystem reuse)
- [ ] SQL Formatter & parameterized queries (`:param` / `$1` prompt dialog)
- [ ] Saved Queries / Snippets, Command Palette (`Ctrl+K`), Quick Object Jump (`Ctrl+P`)
- [ ] DDL Viewer (`CREATE TABLE ...`) & Visual Table Designer with `ALTER TABLE` preview
- [ ] Streaming Export (CSV, JSON, NDJSON, SQL `INSERT`, Markdown, `.xlsx`)
- [ ] Import Wizard (CSV / JSON with column mapping & preview)
- [ ] Streaming SQL script runner & dump/restore with progress

## `v1.0.0` — Stable Release & Cross-Platform Distribution

- [ ] Workspace & open-tab persistence across restarts, multi-result-set tabs
- [ ] Stress testing & memory profiling on 100k+ row result sets and wide schemas
- [ ] Cross-platform packaging via `gpui-release.yml` (Linux `.AppImage`/`.deb`/`.rpm`/`.tar.gz`/Flatpak/AUR, macOS `aarch64` & `x86_64`, Windows `.exe`/`.msi`)
- [ ] Complete documentation, keyboard shortcuts reference, and `v1.0.0` release notes

## `v1.1` — Diagnostics & Monitoring

- [ ] Visual `EXPLAIN` / `EXPLAIN ANALYZE` execution plan tree (cost & seq-scan highlights)
- [ ] Active Sessions / Running Queries monitor (`pg_stat_activity`, `SHOW FULL PROCESSLIST`, `sys.dm_exec_requests`) with Kill Query
- [ ] Server Status & Database/Table Size dashboard

## `v2.0` — Visual Architecture & Diff Tools

- [ ] Interactive ER Diagram canvas (auto-layout from Foreign Keys, pan/zoom, schema filter, SVG/PNG export)
- [ ] Schema Diff (compare two databases and generate `ALTER` migration script)
- [ ] Data Diff between two tables
