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

- [x] MySQL / MariaDB driver (`mysql_async` + TLS)
- [x] Microsoft SQL Server (MSSQL) driver (`tiberius` pure Rust TDS)
- [x] Built-in SSH Tunnel (`russh`) with Password / Private Key + Passphrase stored in vault
- [x] Extended SSL/TLS modes (`disable`, `prefer`, `require`, `verify-ca`, `verify-full`, custom CA/Cert)
- [x] Production Safety Guard (environment color badges on tabs/status bar, strict Read-Only enforcement in `kdata-core`, confirmation for `DROP`/`TRUNCATE`/unscoped `UPDATE`/`DELETE`)
- [x] Safe Inline Editing (staging edits, insert/duplicate/delete rows, Preview SQL, transactional Commit/Revert)
- [x] Cell Inspector drawer (pretty JSON/JSONB, XML/Long Text, UUID, Timestamp timezone switcher, Hex/Base64 for BLOB/BYTEA)
- [x] Foreign Key navigation (jump to referenced parent row)

## `v0.3.0` — NoSQL: Redis & MongoDB

- [x] Redis driver (`redis`, TLS + SSH Tunnel)
- [x] Redis Key Browser tree grouped by `:` using safe cursor-based `SCAN`
- [x] Redis native key inspection (String, Hash, List, Set, Sorted Set, TTL, memory usage)
- [x] Interactive Redis CLI Console
- [x] MongoDB driver (`mongodb` official driver)
- [x] MongoDB Table view (auto-flattened BSON) & JSON command execution
- [x] MongoDB Filter, Index listing & mutation support

## `v0.4.0` — Productivity, Schema Tools & Import/Export

- [ ] Schema-aware SQL autocomplete popup (tracked for `klpod221-kit` `0.5.0` `CodeEditor`)
- [x] SQL Formatter & parameterized queries (`:param` prompt dialog)
- [x] Saved Queries / Snippets & Command Palette (`Ctrl+K`)
- [x] DDL Viewer (`CREATE TABLE ...` / Redis key info / MongoDB indexes)
- [x] Streaming Export (CSV, JSON, NDJSON, SQL `INSERT`, Markdown)
- [x] Import (CSV / JSON)
- [x] SQL script loader (`.sql`)

## `v1.0.0` — Stable Release & Cross-Platform Distribution

- [x] Workspace & open-tab persistence across restarts, multi-result-set tabs
- [x] Cross-platform packaging via `gpui-release.yml` (Linux `.AppImage`/`.deb`/`.rpm`/`.tar.gz`/Flatpak/AUR, macOS `aarch64` & `x86_64`, Windows `.exe`/`.msi`)
- [x] Complete documentation and keyboard shortcuts reference

## `v1.1` — Diagnostics & Monitoring

- [ ] Visual `EXPLAIN` / `EXPLAIN ANALYZE` execution plan tree (cost & seq-scan highlights)
- [ ] Active Sessions / Running Queries monitor (`pg_stat_activity`, `SHOW FULL PROCESSLIST`, `sys.dm_exec_requests`) with Kill Query
- [ ] Server Status & Database/Table Size dashboard

## `v2.0` — Visual Architecture & Diff Tools

- [ ] Interactive ER Diagram canvas (auto-layout from Foreign Keys, pan/zoom, schema filter, SVG/PNG export)
- [ ] Schema Diff (compare two databases and generate `ALTER` migration script)
- [ ] Data Diff between two tables
