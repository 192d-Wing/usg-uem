// Thin typed wrapper over fetch. The backend exposes its wire types via
// `components.schemas` in `/api/v1/public/openapi.json`, but per-route
// `#[utoipa::path]` annotations aren't wired yet, so `paths` in
// `types.ts` is empty. Until those land, we declare endpoints here and
// type their responses against the published schemas.

import type { components } from './types';

export type Schemas = components['schemas'];

const DEV_ADMIN_EMAIL =
  (import.meta.env.VITE_DEV_ADMIN_EMAIL as string | undefined) ?? 'admin@local';

function adminHeaders(extra?: HeadersInit): HeadersInit {
  return {
    'X-Dev-Admin-Email': DEV_ADMIN_EMAIL,
    'Content-Type': 'application/json',
    ...(extra ?? {}),
  };
}

export class ApiError extends Error {
  status: number;
  body: unknown;
  constructor(status: number, body: unknown) {
    super(`HTTP ${status}`);
    this.status = status;
    this.body = body;
  }
}

async function request<T>(
  method: string,
  path: string,
  body?: unknown,
  init: RequestInit = {},
): Promise<T> {
  const resp = await fetch(path, {
    method,
    headers: adminHeaders(init.headers),
    body: body !== undefined ? JSON.stringify(body) : null,
    ...init,
  });
  if (!resp.ok) {
    const err = await resp.json().catch(() => ({ status: resp.status }));
    throw new ApiError(resp.status, err);
  }
  if (resp.status === 204) return undefined as T;
  return (await resp.json()) as T;
}

// ─── Admin: identity ─────────────────────────────────────────────────────

export interface AdminPrincipal {
  user_id: string;
  tenant_id: string;
  email: string;
  roles: string[];
  permissions: string[];
}

export const api = {
  health: () => fetch('/healthz').then((r) => r.ok),

  // Public
  version: () =>
    request<{ service: string; version: string; rust_version: string }>(
      'GET',
      '/api/v1/public/version',
    ),

  // Admin: applications
  listApplications: () =>
    request<Schemas['ApplicationDto'][]>('GET', '/api/v1/admin/applications'),
  getApplication: (id: string) =>
    request<Schemas['ApplicationDto']>('GET', `/api/v1/admin/applications/${id}`),
  createApplication: (req: Schemas['CreateApplicationRequest']) =>
    request<Schemas['ApplicationDto']>('POST', '/api/v1/admin/applications', req),

  // Admin: devices
  listDevices: (params: { q?: string; limit?: number } = {}) => {
    const qs = new URLSearchParams();
    if (params.q) qs.set('q', params.q);
    if (params.limit) qs.set('limit', String(params.limit));
    const tail = qs.toString();
    return request<Schemas['DeviceSummary'][]>(
      'GET',
      `/api/v1/admin/devices${tail ? `?${tail}` : ''}`,
    );
  },
  getDevice: (id: string) =>
    request<Schemas['DeviceSummary']>('GET', `/api/v1/admin/devices/${id}`),

  // Admin: enrollment tokens
  mintEnrollmentToken: (profileId: string) =>
    request<{ token_id: string; token: string; expires_at: string }>(
      'POST',
      `/api/v1/admin/enrollment-profiles/${profileId}/tokens`,
      {},
    ),

  // Admin: audit log
  searchAudit: (params: { limit?: number } = {}) => {
    const qs = new URLSearchParams();
    if (params.limit) qs.set('limit', String(params.limit));
    return request<Schemas['AuditEventDto'][]>(
      'GET',
      `/api/v1/admin/audit-events${qs.toString() ? `?${qs}` : ''}`,
    );
  },
};
