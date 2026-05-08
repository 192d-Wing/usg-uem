# USG-UEM

Sovereign, self-hosted Unified Endpoint Management platform for USG/DoD-style
environments. Feature-parity goal with Microsoft Intune across enrollment,
inventory, application deployment, Windows update management, configuration
and compliance policy, security baselines, remote actions, and reporting.

> Status: scaffolding + MVP check-in / app deployment loop. Everything outside
> the MVP is intentionally stubbed with `TODO(prod)` markers.

## Components

- `backend/`  — Rust workspace. Stateless API services, workers, shared types.
- `agent/`    — Rust workspace. Windows endpoint agent (service-host).
- `frontend/` — React + TypeScript admin portal.
- `deploy/`   — Dockerfiles, docker-compose, Kubernetes/Helm scaffolding.
- `docs/`     — Architecture, security, and API documentation.

## Pull-model overview

The endpoint never accepts inbound connections. The agent runs as a Windows
service, periodically checks in over mTLS, and pulls policy bundles, app and
update assignments, and queued remote actions. Package and update content is
served from CDN / on-prem mirrors so the management plane stays small.

```text
[ Endpoint Agent ] --(mTLS check-in)--> [ Management API ]
       |                                       |
       |<--(signed bundle: policy, apps,---->  |
       |    updates, actions, CDN map)         |
       |                                       |
       +--(HTTPS GET package, hash check)----> [ CDN / Object Store ]
```

## Quickstart (local dev)

```sh
# from repo root
cp .env.example .env
docker compose -f deploy/docker-compose.yml up -d postgres redis minio
(cd backend && cargo run -p api-server)
(cd frontend && npm install && npm run dev)
```

See `docs/architecture.md` for the full system design and `docs/security.md`
for the security model (mTLS, signed bundles, audit, FIPS/STIG posture).

## Repository layout

```text
usg-uem/
├── backend/           Rust workspace (API, workers, shared types)
│   ├── crates/
│   └── migrations/    SQLx migrations for PostgreSQL
├── agent/             Rust workspace (Windows agent + crates)
│   └── crates/
├── frontend/          React + TS admin portal (Vite)
├── deploy/            Dockerfiles, compose, k8s/helm
├── docs/              Architecture, security, API docs
└── scripts/           Local dev helpers
```

## License

See `LICENSE`.
