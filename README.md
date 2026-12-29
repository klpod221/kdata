<div align="center">
    <img src="assets/logo.svg" alt="KData Logo" width="96" />
    <h1>KData: Fast Pure-Rust GPUI Database Client</h1>
    <p>A lightweight, GPU-accelerated multi-engine database client built in pure Rust with GPUI and <code>klpod221-kit</code> — engineered for fast connections, instant query execution, and calm DataGrip-inspired workflows.</p>
    <img src="https://img.shields.io/github/last-commit/klpod221/kdata?style=for-the-badge&color=8b5cf6&labelColor=111827" alt="Last Commit">
    <img src="https://img.shields.io/github/stars/klpod221/kdata?style=for-the-badge&color=facc15&labelColor=111827" alt="GitHub Stars">
    <img src="https://img.shields.io/github/repo-size/klpod221/kdata?style=for-the-badge&color=a78bfa&labelColor=111827" alt="Repo Size">
    <img src="https://img.shields.io/badge/License-GPL--3.0--or--later-blue.svg?style=for-the-badge&color=34d399&labelColor=111827" alt="License">
    <img src="https://img.shields.io/badge/Rust-GPUI-8b5cf6?style=for-the-badge&labelColor=111827" alt="Rust GPUI">
    <br/>
    <a href="https://github.com/sponsors/klpod221">
        <img src="https://img.shields.io/badge/Sponsor-GitHub-ea4aaa?style=for-the-badge&logo=github&labelColor=111827" alt="GitHub Sponsors">
    </a>
    <a href="https://www.buymeacoffee.com/klpod221">
        <img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-ffdd00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black&labelColor=111827" alt="Buy Me a Coffee">
    </a>
</div>

## 📝 Description

**KData** is a native, GPU-accelerated database client in the **[klpod221-app](https://github.com/klpod221)** ecosystem alongside [Kerminal](https://github.com/klpod221/kerminal), [KReq](https://github.com/klpod221/kreq), and [KBox](https://github.com/klpod221/kbox). Built on **`klpod221-kit`**, it targets **PostgreSQL**, **MySQL / MariaDB**, **SQLite**, **MSSQL**, **Redis**, and **MongoDB** with zero JVM or Electron overhead.

See [ROADMAP.md](ROADMAP.md) for the full progression from `v0.1.0` to `v1.0.0` and beyond.

## ✨ Current Features (`v0.1.0`)

- **SQLite & PostgreSQL drivers**: Pure-Rust `rusqlite` (bundled) and `tokio-postgres` + `rustls` TLS
- **Connection Manager**: Paste connection URIs (`postgres://...`, `sqlite://...`), environment tags (`Local`, `Dev`, `Staging`, `Production`), Read-Only flag, and **Test Connection** (server version + latency `ms`)
- **Encrypted Credential Vault (`klpod221-vault`)**: Database passwords encrypted at rest with AES-256-GCM + OS Keychain (`.vault.key` fallback)
- **Schema Explorer**: Hierarchical `TreeView` for databases/schemas, tables, views, columns, indexes, and foreign keys with quick filter
- **Multi-Tab SQL Editor**: `CodeEditor` with SQL syntax highlighting, `Ctrl+Enter` execution, **Cancel Query**, execution timing, and messages pane
- **Virtualized Data Grid**: `DataTable` supporting server-side lazy pagination/sorting/filtering for table browsing and instant local copy (`CSV`, `TSV`, `JSON`, `SQL INSERT`)
- **Query History Drawer**: Searchable history log with one-click reopen in a new SQL tab
- **Unified Flat UI**: Violet accent (`#8b5cf6` dark / `#7c3aed` light), Dark/Light mode, and built-in Update Checker

## ⌨️ Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+Enter` | Execute active SQL query |
| `Esc` | Close active modal |

## 🚀 Development

### Prerequisites
- **Rust** (latest stable, with `cargo`)
- **System libraries** (Linux): Wayland/X11, Vulkan/OpenGL, `fontconfig`, and `libxkbcommon` development headers

### Build & Run

```bash
git clone https://github.com/klpod221/kdata.git
cd kdata

# Run in development mode
cargo run -p kdata-app

# Run architecture check, workspace check, and unit tests
cargo xtask ci

# Lint Rust workspace
cargo clippy --workspace --all-targets

# Build release binary
cargo build --release
```

### Project Structure

- **`crates/kdata-core`**: Pure Rust domain logic (unified `DatabaseDriver` trait, SQLite & PostgreSQL drivers, URI parser, `CredentialVault`, and local SQLite metadata store) with zero `gpui` dependencies.
- **`crates/kdata-app`**: Desktop binary (`kdata`) built with GPUI 0.3, `klpod221-ui`, and `klpod221-gpui`.
- **`xtask`**: Developer tooling (`cargo xtask ci` enforces crate boundaries, checks, and tests).

## 🤝 Contributing

Contributions are welcome! Please follow these guidelines:

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## 📝 License

This project is licensed under the [GPL-3.0 License](https://www.gnu.org/licenses/gpl-3.0.html) - see the [LICENSE](LICENSE) file for details.

## 👤 Author

**Bùi Thanh Xuân (klpod221)**

- Website: [klpod221.com](https://klpod221.com)
- GitHub: [@klpod221](https://github.com/klpod221)
- Email: [klpod221@gmail.com](mailto:klpod221@gmail.com)

## ⭐ Star History

<a href="https://www.star-history.com/?repos=klpod221%2Fkdata&type=date&legend=bottom-right">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=klpod221/kdata&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=klpod221/kdata&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=klpod221/kdata&type=date&legend=top-left" />
 </picture>
</a>

---

<div align="center">
    <p>Made with ❤️ by klpod221</p>
    <p>⭐ Star this repository if you find it helpful!</p>
</div>
