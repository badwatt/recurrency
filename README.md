<p align="center">
  <img src="frontend/assets/icons/clock-1024.png" width="96" alt="Recurrency">
</p>

<h1 align="center">Recurrency</h1>

<p align="center">
  <strong>Every expense is a subscription.</strong><br>
  A calm, self-hosted tracker for recurring payments, one-off expenses and debts.
</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-1.100-orange?logo=rust&logoColor=white">
  <img alt="Dioxus" src="https://img.shields.io/badge/UI-Dioxus%200.7-6f42c1">
  <img alt="PostgreSQL" src="https://img.shields.io/badge/Database-PostgreSQL%2018-336791?logo=postgresql&logoColor=white">
  <img alt="Docker" src="https://img.shields.io/badge/Deploy-Docker-2496ed?logo=docker&logoColor=white">
  <br>
  <a href="https://github.com/badwatt/recurrency/actions/workflows/test.yml"><img alt="Test" src="https://github.com/badwatt/recurrency/actions/workflows/test.yml/badge.svg"></a>
  <a href="https://github.com/badwatt/recurrency/actions/workflows/release.yml"><img alt="Release" src="https://github.com/badwatt/recurrency/actions/workflows/release.yml/badge.svg"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#features">Features</a> ·
  <a href="#configuration">Configuration</a> ·
  <a href="#development">Development</a>
</p>

---

Recurrency shows what your commitments really cost. Instead of treating a
subscription as a single purchase, it keeps the next charge, the account it
leaves from and the months ahead in one place.

It answers three questions without a spreadsheet:

- **What do I need to transfer this month?**
- **What is still pending from today?**
- **Would I subscribe to this again today?**

One Rust codebase — **Axum** for the API, **Dioxus** for the interface — runs as
an all-in-one Docker image, a standalone binary and a desktop or Android app.

---

## Quick start

### Docker

```bash
docker run -d \
  --name recurrency \
  -p 80:80 -p 8080:80 \
  -v recurrency_db:/var/lib/postgresql/18/main \
  ghcr.io/badwatt/recurrency:latest
```

Open **http://localhost**. One binary serves both the UI and the API:

| Service | URL |
| --- | --- |
| Web UI | `http://localhost` |
| API | `http://localhost/api` |
| API (direct) | `http://localhost:8080/api` |

The image bundles **PostgreSQL 18**. Set `DATABASE_URL` to point at an external
database instead; the entrypoint then skips the bundled one.

> [!TIP]
> Pin a release in production, for example
> `ghcr.io/badwatt/recurrency:26.12.16`.

### From source

You need Nix, plus Docker or Podman for the development database.

```bash
git clone https://github.com/badwatt/recurrency.git
cd recurrency
nix develop
cargo up
```

`cargo up` starts PostgreSQL, the Axum backend and the Dioxus dev server.

| Service | URL |
| --- | --- |
| Web UI | `http://localhost:1420` |
| API | `http://localhost:8080/api` |
| PostgreSQL | `localhost:5432` |

Press `Ctrl+C` to stop everything, or `cargo down` from another shell.

> [!NOTE]
> `cargo up` enables demo mode locally; the production image ships with it off.
> Do not enable it on an instance that holds real data.

---

## Screenshots

![Dashboard](assets/dashboard.png)

The dashboard is a monthly transfer ledger: what each account needs, what is
already covered and what is still pending.

| Money | Calendar |
| :---: | :---: |
| ![Money](assets/money.png) | ![Calendar](assets/calendar.png) |

![Reports](assets/reports.png)

Money unifies subscriptions, budgets, one-off payments and debts behind one
filter row and one sort. The calendar places every charge on its day. Reports
turn the same data into a centred nine-month trend, category and account
breakdowns, and a paginated PDF.

---

## Features

- **Monthly plan** — what to transfer and what is still pending, computed from
  the charges due from today through the end of the month, per account and per
  category.
- **Any schedule** — daily, weekly, monthly, quarterly or yearly, several days per
  month, or fixed annual dates. Each annual date can carry its own amount.
- **One-off payments** — they live beside subscriptions and debts; pause one and
  it stays in its recorded month instead of moving.
- **Debts** — manual balances or automatic month-by-month plans. Every recorded
  payment becomes a linked expense, and an automatic debt shows its instalment
  with the remaining balance as *Pending*.
- **Calendar** — charges and transactions per day, with a day detail that can add
  a payment straight into the editor.
- **Reports** — a nine-month trend centred on the selected month, category,
  account and type breakdowns, every charge of the month, and PDF/CSV export. The
  PDF starts with the total, categories, accounts and trend, then types, and
  gives the full charge list its own pages.
- **Multi-currency** — the active ISO 4217 currencies, converted with daily rates.
- **Notifications** — email, ntfy, Gotify, Telegram, Discord, Slack, generic
  webhooks, plus a scheduled summary.
- **AI assistant** — bring your own OpenAI-compatible key; it stays encrypted on
  the server.
- **Privacy mode** — one click blurs every amount, in the UI and in charts.
- **Every device** — responsive web UI, desktop bundles and an Android APK with a
  native back button.
- **Local mode** — opt-in device-local storage without a server.
- **Backups** — automatic PostgreSQL dumps with validated restores, plus JSON
  export and import.

---

## How it fits together

```text
┌──────────────────────────────────┐
│ Browser · desktop · Android      │
│ Dioxus UI · local mode           │
└───────────────┬──────────────────┘
                │ HTTP / JSON
┌───────────────▼──────────────────┐
│ Axum API                         │
│ auth · money · debts · reports   │
└───────────────┬──────────────────┘
                │ SQL
┌───────────────▼──────────────────┐
│ PostgreSQL 18                    │
│ users · accounts · schedules     │
└──────────────────────────────────┘
```

The backend is organised by feature, and the domain never depends on Axum or
SQLx. The frontend talks to the same REST contract whether it runs in a browser,
on the desktop, on Android or against its local store.

---

## Configuration

The image works with no configuration: the first boot generates a JWT secret,
creates the schema and stores that secret in the database.

| Variable | Default | Purpose |
| --- | --- | --- |
| `DATABASE_URL` | bundled PostgreSQL | External PostgreSQL connection |
| `DATABASE_MAX_CONNECTIONS` | `5` | Cap on database connections |
| `APP_PORT` | `80` in Docker, `8080` locally | Listen port |
| `JWT_SECRET` | generated in the database | Override the signing secret |
| `ENABLE_DEMO` | `false` | Show the demo login |
| `ENABLE_WEB` | `true` | Serve the embedded UI; `false` for a headless API |
| `CORS_ALLOWED_ORIGIN` | `*` | Restrict browser origins |
| `FIXER_API_KEY` | unset | Use Fixer for exchange rates |
| `NOTIFICATION_ALLOW_PRIVATE_HOSTS` | `false` | Allow webhooks to private addresses |
| `BACKUP_ENABLED` | `true` | Daily logical backups |
| `BACKUP_DIR` | `/var/lib/recurrency/backups` | Backup directory |
| `BACKUP_RETENTION_DAYS` | `7` | Days of dumps to keep |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_ENCRYPTION`, `SMTP_FROM` | unset | Outgoing email |
| `RECURRENCY_DATA_DIR` | `recurrency-data` | Standalone binary data directory |

> [!WARNING]
> PostgreSQL 18 stores its cluster in `/var/lib/postgresql/18/main`. A volume
> created by the old PostgreSQL 15 image must be dumped and restored before
> upgrading. Keep the old volume until the restored instance is verified.

---

## Standalone binary

The same application builds as one native binary with the frontend embedded:

```bash
nix develop
cargo build-app
./target/bin/recurrency --help
```

```bash
# API and web UI
DATABASE_URL="postgres://recurrency:password@localhost:5432/recurrency" \
  ./target/bin/recurrency serve

# API only
ENABLE_WEB=false ./target/bin/recurrency serve
```

Without `DATABASE_URL`, the binary starts a private PostgreSQL under
`./recurrency-data` (override with `RECURRENCY_DATA_DIR`), creates the schema on
first run and stops the database on `Ctrl+C` or `SIGTERM`.

```bash
./target/bin/recurrency migrate --database-url "$DATABASE_URL"
./target/bin/recurrency backup --database-url "$DATABASE_URL"
./target/bin/recurrency doctor
./target/bin/recurrency admin list
./target/bin/recurrency admin create --email admin@example.com --password "$PASSWORD" --name Admin --admin
```

`recurrency backup` writes a validated logical dump and applies the retention
window; the container runs it daily once `/api/ready` succeeds.

---

## Development

Every command below runs inside `nix develop`.

| Task | Command |
| --- | --- |
| Start everything | `cargo up` |
| Stop everything | `cargo down` |
| Database only | `cargo db` |
| Reset the database | `cargo reset` |
| Backend only | `cargo backend` |
| Frontend only | `cargo frontend` |
| All unit tests | `cargo test-all` |
| Format | `cargo fmt-all` |
| Clippy | `cargo clippy-all` |
| Coverage | `cargo coverage` |
| Tailwind CSS | `cargo css` |
| Android APK | `cargo build-android` |
| Desktop bundle | `cargo build-desktop` |

Builds and bundles land in `target/bin/`.

### Project layout

```text
backend/src/
├── auth/              JWT, registration, login
├── accounts/          mandatory budgeting accounts
├── subscriptions/     recurrence engine and CRUD
├── one_off_payments/  one-time expenses
├── categories/        optional categories and icons
├── currency/          exchange rates and conversion
├── debts/             manual and automatic debts
├── notifications/     delivery channels and scheduler
├── reports/           trends, breakdowns and exports
├── backup/            dumps, restores and JSON export
├── ai/ · admin/ · email/ · logos/ · preferences/
└── shared/            database, auth extractor, app state

frontend/src/
├── pages/             one module per screen
├── components/        atoms, molecules and organisms
├── api/               HTTP client, cached per resource
├── state/             signals, sessions and device preferences
├── storage/           server and local storage behind one interface
├── layout/            app and settings shells
├── models/            shared types
├── utils/             dates, recurrence, currency, PDF
└── theme/             the theme catalogue and its tokens

tools/src/             cargo up/down/build-* and the Android patcher
vendor/                patched tao and dioxus-desktop
```

### Tests

```bash
cargo test-all
```

Integration tests need a disposable PostgreSQL:

```bash
docker compose -f docker/docker-compose.test.yml up -d
cd backend
DATABASE_URL="postgres://recurrency:recurrency_test_password@localhost:5433/recurrency_test" \
  JWT_SECRET=test-secret \
  cargo test --features integration-tests
docker compose -f docker/docker-compose.test.yml down -v
```

CI enforces **85% backend** and **76% frontend** line coverage. Both jobs use the
Rust channel pinned in `rust-toolchain.toml` — the same one the dev shell reads —
so a lint that appears locally appears in CI too.

### macOS and Gatekeeper

Release DMGs are ad-hoc signed, not notarized. If macOS reports the app as
damaged, clear the quarantine flag:

```bash
xattr -dr com.apple.quarantine /Applications/Recurrency.app
```

### Releasing

A release starts when `version` changes in the workspace `Cargo.toml`: the
workflow derives the `v<version>` tag, verifies fmt, Clippy and tests, then
publishes the Docker image, the binary, the APK and the desktop bundles.
Re-running it is idempotent.

---

## Security

- Passwords are hashed and sessions use JWT.
- AI keys and delivery secrets are encrypted at rest.
- Demo accounts are never administrators and are excluded from backups.
- Put Recurrency behind HTTPS when exposing it outside your network, and keep the
  database and backup volumes private: they contain financial data.
