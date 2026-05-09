# Multi-stage frontend build. Builder produces the Vite static bundle,
# runtime is nginx serving the SPA and reverse-proxying /api → api-server.
#
# Build context is the repo root:
#     docker build -f deploy/docker/frontend.Dockerfile -t usg-uem/frontend .

# ─── Builder ─────────────────────────────────────────────────────────────
FROM node:22-alpine AS builder
WORKDIR /work

COPY frontend/package.json frontend/package-lock.json ./
# --legacy-peer-deps: the Vite scaffold pinned TypeScript 6.x but
# openapi-typescript still peers on TS ^5.x. Output codegen is
# TS-version-agnostic. Track via the M4 follow-ups in ROADMAP.
RUN npm ci --legacy-peer-deps

COPY frontend/ ./
RUN npm run build

# ─── Runtime ─────────────────────────────────────────────────────────────
FROM nginx:1.27-alpine AS runtime

COPY --from=builder /work/dist /usr/share/nginx/html
COPY deploy/docker/frontend.nginx.conf /etc/nginx/conf.d/default.conf

EXPOSE 80
