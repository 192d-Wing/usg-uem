# Bare-metal / systemd install

The two unit files in this directory bring up the api-server and the
worker as systemd services, suitable for an air-gapped deploy without
docker.

## Layout

```
/usr/local/bin/usg-uem-api-server     binary (cargo build --release)
/usr/local/bin/usg-uem-worker         binary
/etc/usg-uem/api.env                  EnvironmentFile (RUST_LOG, DATABASE_URL, …)
/etc/usg-uem/worker.env               EnvironmentFile
/var/lib/usg-uem/                     StateDirectory (managed by systemd)
```

## Install

```sh
# 1. user
sudo useradd --system --no-create-home --shell /usr/sbin/nologin usg-uem

# 2. binaries (built from source on a buildbox)
sudo install -m 0755 backend/target/release/api-server /usr/local/bin/usg-uem-api-server
sudo install -m 0755 backend/target/release/worker     /usr/local/bin/usg-uem-worker

# 3. config
sudo install -d -m 0750 -o usg-uem -g usg-uem /etc/usg-uem
sudo cp .env.example /etc/usg-uem/api.env
sudo cp .env.example /etc/usg-uem/worker.env
sudo chmod 0640 /etc/usg-uem/*.env
sudo chown root:usg-uem /etc/usg-uem/*.env

# 4. units
sudo install -m 0644 deploy/systemd/usg-uem-api.service    /etc/systemd/system/
sudo install -m 0644 deploy/systemd/usg-uem-worker.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now usg-uem-api.service usg-uem-worker.service
```

## Notes

- The unit files apply systemd's standard hardening directives
  (`ProtectSystem=strict`, `NoNewPrivileges`, `MemoryDenyWriteExecute`,
  empty `CapabilityBoundingSet`). If you put the binary somewhere
  outside `/usr/local/bin`, adjust `ExecStart`.
- `EnvironmentFile=/etc/usg-uem/{api,worker}.env` keeps secrets out of
  the unit file. Use `0640 root:usg-uem` so only the service user can
  read it.
- Postgres is required to be on the same host (or reachable). The unit
  declares `Requires=postgresql.service` — drop or replace if you run
  Postgres on a separate machine.
- For ATO posture (M7), wrap the api-server with an mTLS-terminating
  reverse proxy (see `deploy/nginx/device-mtls.conf`).
