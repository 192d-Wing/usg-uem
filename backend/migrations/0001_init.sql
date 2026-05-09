-- USG-UEM core schema, initial migration.
--
-- Conventions:
--   * UUIDs everywhere (gen_random_uuid()).
--   * tenant_id NOT NULL on every row that holds tenant data, indexed first.
--   * timestamps in UTC, with check constraints on logical ordering.
--   * High-volume tables (checkins, audit, deployment_status, update_device_status)
--     are PARTITIONed by created_at month — see 0002_partitions.sql.

CREATE EXTENSION IF NOT EXISTS pgcrypto;
CREATE EXTENSION IF NOT EXISTS citext;

-- ─── Tenants and identity ──────────────────────────────────────────────────

CREATE TABLE tenants (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug            CITEXT NOT NULL UNIQUE,
    display_name    TEXT NOT NULL,
    classification  TEXT NOT NULL DEFAULT 'unclassified',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at      TIMESTAMPTZ
);

CREATE TABLE users (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id     UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    email         CITEXT NOT NULL,
    display_name  TEXT,
    oidc_subject  TEXT,
    is_disabled   BOOLEAN NOT NULL DEFAULT false,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_login_at TIMESTAMPTZ,
    UNIQUE (tenant_id, email)
);
CREATE INDEX users_oidc_subject_idx ON users (oidc_subject) WHERE oidc_subject IS NOT NULL;

CREATE TABLE roles (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   UUID REFERENCES tenants(id) ON DELETE CASCADE, -- NULL = built-in role
    name        TEXT NOT NULL,
    description TEXT,
    is_builtin  BOOLEAN NOT NULL DEFAULT false,
    UNIQUE NULLS NOT DISTINCT (tenant_id, name)
);

CREATE TABLE permissions (
    id      UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code    TEXT NOT NULL UNIQUE,         -- e.g. "applications:write"
    description TEXT
);

CREATE TABLE role_permissions (
    role_id       UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

CREATE TABLE user_roles (
    user_id   UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id   UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, role_id)
);

-- ─── Devices ───────────────────────────────────────────────────────────────

CREATE TABLE devices (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    hostname        TEXT NOT NULL,
    serial_number   TEXT,
    manufacturer    TEXT,
    model           TEXT,
    os_family       TEXT NOT NULL,        -- 'windows','macos','linux','ios','android'
    os_version      TEXT,
    os_build        TEXT,
    architecture    TEXT,                 -- 'x64','arm64',...
    enrollment_profile_id UUID,
    update_ring_id  UUID,
    compliance_state TEXT NOT NULL DEFAULT 'unknown',  -- compliant/non_compliant/grace/unknown
    last_checkin_at TIMESTAMPTZ,
    last_seen_ip    INET,
    agent_version   TEXT,
    primary_user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    is_retired      BOOLEAN NOT NULL DEFAULT false,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX devices_tenant_idx           ON devices (tenant_id);
CREATE INDEX devices_tenant_hostname_idx  ON devices (tenant_id, hostname);
CREATE INDEX devices_tenant_lastcheckin_idx ON devices (tenant_id, last_checkin_at DESC);

CREATE TABLE device_identities (
    id                     UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    device_id              UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    cert_thumbprint_sha256 BYTEA NOT NULL UNIQUE,
    cert_pem               TEXT NOT NULL,
    not_before             TIMESTAMPTZ NOT NULL,
    not_after              TIMESTAMPTZ NOT NULL,
    revoked_at             TIMESTAMPTZ,
    created_at             TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX device_identities_device_idx ON device_identities (device_id);

-- ─── Enrollment ────────────────────────────────────────────────────────────

CREATE TABLE enrollment_profiles (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    name            TEXT NOT NULL,
    os_family       TEXT NOT NULL,
    naming_template TEXT,                 -- e.g. "USG-{{serial}}"
    default_groups  UUID[] NOT NULL DEFAULT '{}',
    initial_policy_assignments UUID[] NOT NULL DEFAULT '{}',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, name)
);

CREATE TABLE enrollment_tokens (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    profile_id      UUID NOT NULL REFERENCES enrollment_profiles(id) ON DELETE CASCADE,
    secret_hash     BYTEA NOT NULL,       -- HMAC-SHA-256(secret, pepper)
    max_uses        INT NOT NULL DEFAULT 1,
    used_count      INT NOT NULL DEFAULT 0,
    not_before      TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at      TIMESTAMPTZ NOT NULL,
    revoked_at      TIMESTAMPTZ,
    created_by      UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (expires_at > not_before),
    CHECK (used_count >= 0 AND used_count <= max_uses)
);
CREATE INDEX enrollment_tokens_tenant_idx ON enrollment_tokens (tenant_id);

-- ─── Inventory ─────────────────────────────────────────────────────────────

-- Most-recent inventory per device, JSONB for flexibility. History lives in
-- device_inventory_history (added in a later migration).
CREATE TABLE device_inventory (
    device_id   UUID PRIMARY KEY REFERENCES devices(id) ON DELETE CASCADE,
    tenant_id   UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    collected_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Stable, indexed fields:
    tpm_present     BOOLEAN,
    secure_boot     BOOLEAN,
    bitlocker_state TEXT,                  -- 'on','off','suspended','unknown'
    cpu_model       TEXT,
    cpu_cores       INT,
    ram_bytes       BIGINT,
    -- Flexible payload:
    network_adapters JSONB NOT NULL DEFAULT '[]'::jsonb,
    disks            JSONB NOT NULL DEFAULT '[]'::jsonb,
    installed_apps   JSONB NOT NULL DEFAULT '[]'::jsonb,
    installed_updates JSONB NOT NULL DEFAULT '[]'::jsonb,
    local_users      JSONB NOT NULL DEFAULT '[]'::jsonb,
    raw              JSONB NOT NULL DEFAULT '{}'::jsonb
);
CREATE INDEX device_inventory_tenant_idx ON device_inventory (tenant_id);

-- ─── Applications ──────────────────────────────────────────────────────────

CREATE TABLE applications (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    publisher   TEXT,
    description TEXT,
    category    TEXT,
    icon_url    TEXT,
    is_archived BOOLEAN NOT NULL DEFAULT false,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, name)
);
CREATE INDEX applications_tenant_idx ON applications (tenant_id);

CREATE TABLE application_versions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    application_id  UUID NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    version         TEXT NOT NULL,
    architecture    TEXT NOT NULL DEFAULT 'x64',
    install_context TEXT NOT NULL DEFAULT 'system',  -- 'system'|'user'
    install_command TEXT NOT NULL,
    uninstall_command TEXT,
    install_timeout_secs INT NOT NULL DEFAULT 1800,
    restart_behavior TEXT NOT NULL DEFAULT 'if_required',  -- 'never','if_required','always','soft','hard'
    return_codes    JSONB NOT NULL DEFAULT '[]'::jsonb,
    superseded_by   UUID REFERENCES application_versions(id) ON DELETE SET NULL,
    notes           TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (application_id, version, architecture)
);
CREATE INDEX application_versions_app_idx ON application_versions (application_id);

CREATE TABLE application_packages (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id          UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    application_version_id UUID NOT NULL REFERENCES application_versions(id) ON DELETE CASCADE,
    object_key         TEXT NOT NULL,         -- key in object store
    size_bytes         BIGINT NOT NULL,
    sha256             BYTEA NOT NULL,        -- 32 bytes
    signature          BYTEA,                 -- ed25519, optional
    content_type       TEXT,
    file_name          TEXT,
    uploaded_by        UUID REFERENCES users(id) ON DELETE SET NULL,
    uploaded_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (application_version_id)
);

CREATE TABLE application_detection_rules (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    application_version_id UUID NOT NULL REFERENCES application_versions(id) ON DELETE CASCADE,
    -- 'msi' | 'file' | 'registry' | 'script'
    kind               TEXT NOT NULL,
    -- Polymorphic payload validated in application code.
    spec               JSONB NOT NULL
);

CREATE TABLE application_requirement_rules (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    application_version_id UUID NOT NULL REFERENCES application_versions(id) ON DELETE CASCADE,
    kind               TEXT NOT NULL,         -- 'os_min_build','disk_free','ram_min','arch','custom_script'
    spec               JSONB NOT NULL
);

CREATE TABLE application_dependencies (
    application_version_id UUID NOT NULL REFERENCES application_versions(id) ON DELETE CASCADE,
    depends_on_version_id  UUID NOT NULL REFERENCES application_versions(id) ON DELETE CASCADE,
    auto_install           BOOLEAN NOT NULL DEFAULT true,
    PRIMARY KEY (application_version_id, depends_on_version_id)
);

-- ─── Groups / targeting ────────────────────────────────────────────────────

CREATE TABLE groups (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    kind        TEXT NOT NULL,         -- 'static','dynamic'
    description TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, name)
);

CREATE TABLE group_memberships (
    group_id  UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    device_id UUID REFERENCES devices(id) ON DELETE CASCADE,
    user_id   UUID REFERENCES users(id) ON DELETE CASCADE,
    target_id UUID GENERATED ALWAYS AS (COALESCE(device_id, user_id)) STORED,
    added_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- exactly one target type:
    CHECK ((device_id IS NULL) <> (user_id IS NULL)),
    PRIMARY KEY (group_id, target_id)
);

CREATE TABLE dynamic_group_rules (
    group_id   UUID PRIMARY KEY REFERENCES groups(id) ON DELETE CASCADE,
    expression JSONB NOT NULL,            -- AST evaluated by group recompute worker
    last_evaluated_at TIMESTAMPTZ
);

-- ─── Application assignments + deployment status ──────────────────────────

CREATE TABLE application_assignments (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id          UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    application_version_id UUID NOT NULL REFERENCES application_versions(id) ON DELETE CASCADE,
    -- target: at most one of group_id/device_id/user_id is set
    group_id           UUID REFERENCES groups(id) ON DELETE CASCADE,
    device_id          UUID REFERENCES devices(id) ON DELETE CASCADE,
    user_id            UUID REFERENCES users(id) ON DELETE CASCADE,
    intent             TEXT NOT NULL,    -- 'required','available','uninstall'
    priority           INT NOT NULL DEFAULT 100,
    not_before         TIMESTAMPTZ,
    deadline           TIMESTAMPTZ,
    created_by         UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (
      (group_id IS NOT NULL)::int + (device_id IS NOT NULL)::int + (user_id IS NOT NULL)::int = 1
    )
);
CREATE INDEX application_assignments_tenant_idx ON application_assignments (tenant_id);
CREATE INDEX application_assignments_appver_idx ON application_assignments (application_version_id);
CREATE INDEX application_assignments_group_idx  ON application_assignments (group_id) WHERE group_id IS NOT NULL;
CREATE INDEX application_assignments_device_idx ON application_assignments (device_id) WHERE device_id IS NOT NULL;

CREATE TABLE deployment_status (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    assignment_id   UUID NOT NULL REFERENCES application_assignments(id) ON DELETE CASCADE,
    device_id       UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    state           TEXT NOT NULL,     -- 'pending','downloading','installing','installed','failed','retrying','superseded','uninstalled'
    exit_code       INT,
    started_at      TIMESTAMPTZ,
    completed_at    TIMESTAMPTZ,
    last_error      TEXT,
    logs_ref        TEXT,              -- object-store key for verbose logs
    attempt         INT NOT NULL DEFAULT 1,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (assignment_id, device_id)
);
CREATE INDEX deployment_status_tenant_state_idx ON deployment_status (tenant_id, state);
CREATE INDEX deployment_status_device_idx       ON deployment_status (device_id);

-- ─── Policies / compliance / baselines ────────────────────────────────────

CREATE TABLE policies (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    kind        TEXT NOT NULL,         -- 'configuration','compliance','security_baseline'
    os_family   TEXT NOT NULL,
    description TEXT,
    is_archived BOOLEAN NOT NULL DEFAULT false,
    current_version INT NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, name)
);

CREATE TABLE policy_versions (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    policy_id   UUID NOT NULL REFERENCES policies(id) ON DELETE CASCADE,
    version     INT NOT NULL,
    bundle      JSONB NOT NULL,        -- canonical declarative document
    bundle_hash BYTEA NOT NULL,        -- SHA-256 of canonical-json bundle
    signature   BYTEA,                 -- Ed25519 over bundle_hash
    notes       TEXT,
    created_by  UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (policy_id, version)
);

CREATE TABLE policy_assignments (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    policy_id       UUID NOT NULL REFERENCES policies(id) ON DELETE CASCADE,
    group_id        UUID REFERENCES groups(id) ON DELETE CASCADE,
    device_id       UUID REFERENCES devices(id) ON DELETE CASCADE,
    user_id         UUID REFERENCES users(id) ON DELETE CASCADE,
    not_before      TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (
      (group_id IS NOT NULL)::int + (device_id IS NOT NULL)::int + (user_id IS NOT NULL)::int = 1
    )
);
CREATE INDEX policy_assignments_tenant_idx ON policy_assignments (tenant_id);

CREATE TABLE compliance_results (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    device_id       UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    policy_id       UUID NOT NULL REFERENCES policies(id) ON DELETE CASCADE,
    state           TEXT NOT NULL,      -- 'compliant','non_compliant','grace','error'
    findings        JSONB NOT NULL DEFAULT '[]'::jsonb,
    evaluated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (device_id, policy_id)
);

-- ─── Updates ──────────────────────────────────────────────────────────────

CREATE TABLE update_catalog (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    upstream_id  TEXT NOT NULL UNIQUE,   -- KB number / Microsoft Update GUID
    title        TEXT NOT NULL,
    classification TEXT NOT NULL,        -- 'security','quality','feature','driver','servicing'
    severity     TEXT,                   -- 'critical','important','moderate','low','none'
    kb_article   TEXT,
    cve_ids      TEXT[] NOT NULL DEFAULT '{}',
    products     TEXT[] NOT NULL DEFAULT '{}',
    published_at TIMESTAMPTZ,
    superseded_by UUID REFERENCES update_catalog(id) ON DELETE SET NULL,
    metadata     JSONB NOT NULL DEFAULT '{}'::jsonb
);
CREATE INDEX update_catalog_classification_idx ON update_catalog (classification);

CREATE TABLE update_rings (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    name            TEXT NOT NULL,
    kind            TEXT NOT NULL,        -- 'pilot','early','broad','critical','custom'
    quality_deferral_days INT NOT NULL DEFAULT 0,
    feature_deferral_days INT NOT NULL DEFAULT 0,
    pause_until     TIMESTAMPTZ,
    maintenance_window JSONB,             -- { tz, days[], start, duration_min }
    reboot_policy   JSONB,                -- { allowed_hours, force_after_days }
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, name)
);

ALTER TABLE devices
    ADD CONSTRAINT devices_update_ring_fk
    FOREIGN KEY (update_ring_id) REFERENCES update_rings(id) ON DELETE SET NULL;

ALTER TABLE devices
    ADD CONSTRAINT devices_enrollment_profile_fk
    FOREIGN KEY (enrollment_profile_id) REFERENCES enrollment_profiles(id) ON DELETE SET NULL;

CREATE TABLE update_approvals (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    update_id       UUID NOT NULL REFERENCES update_catalog(id) ON DELETE CASCADE,
    ring_id         UUID NOT NULL REFERENCES update_rings(id) ON DELETE CASCADE,
    decision        TEXT NOT NULL,        -- 'approved','denied','deferred'
    decided_by      UUID REFERENCES users(id) ON DELETE SET NULL,
    decided_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    notes           TEXT,
    UNIQUE (tenant_id, update_id, ring_id)
);

CREATE TABLE update_device_status (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    device_id       UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    update_id       UUID NOT NULL REFERENCES update_catalog(id) ON DELETE CASCADE,
    state           TEXT NOT NULL,        -- 'installed','required','pending_reboot','failed','not_applicable','deferred'
    error_code      TEXT,
    last_attempt_at TIMESTAMPTZ,
    UNIQUE (device_id, update_id)
);
CREATE INDEX update_device_status_tenant_idx ON update_device_status (tenant_id, state);

-- ─── Remote actions ───────────────────────────────────────────────────────

CREATE TABLE remote_actions (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id    UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    device_id    UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    kind         TEXT NOT NULL,         -- sync,retire,wipe,reboot,collect_diag,rotate_id,refresh_inv,reinstall_apps,run_remediation,wu_scan,app_scan
    params       JSONB NOT NULL DEFAULT '{}'::jsonb,
    state        TEXT NOT NULL DEFAULT 'queued', -- queued,sent,running,completed,failed,canceled
    queued_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    sent_at      TIMESTAMPTZ,
    completed_at TIMESTAMPTZ,
    result       JSONB,
    requested_by UUID REFERENCES users(id) ON DELETE SET NULL
);
CREATE INDEX remote_actions_device_state_idx ON remote_actions (device_id, state);

-- ─── CDN, packages, agent versions ─────────────────────────────────────────

CREATE TABLE cdn_locations (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   UUID REFERENCES tenants(id) ON DELETE CASCADE,  -- NULL = global
    name        TEXT NOT NULL,
    kind        TEXT NOT NULL,         -- 'public_cdn','internal_mirror','disconnected_mirror'
    base_url    TEXT NOT NULL,
    region      TEXT,
    priority    INT NOT NULL DEFAULT 100,
    is_enabled  BOOLEAN NOT NULL DEFAULT true,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE NULLS NOT DISTINCT (tenant_id, name)
);

CREATE TABLE package_download_events (
    id           BIGSERIAL PRIMARY KEY,
    tenant_id    UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    device_id    UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    package_id   UUID NOT NULL REFERENCES application_packages(id) ON DELETE CASCADE,
    cdn_location_id UUID REFERENCES cdn_locations(id) ON DELETE SET NULL,
    bytes        BIGINT NOT NULL,
    duration_ms  INT NOT NULL,
    succeeded    BOOLEAN NOT NULL,
    occurred_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX package_download_events_tenant_idx ON package_download_events (tenant_id, occurred_at);

CREATE TABLE agent_versions (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    semver        TEXT NOT NULL UNIQUE,
    os_family     TEXT NOT NULL,
    architecture  TEXT NOT NULL,
    object_key    TEXT NOT NULL,
    sha256        BYTEA NOT NULL,
    signature     BYTEA,
    is_current    BOOLEAN NOT NULL DEFAULT false,
    minimum_supported BOOLEAN NOT NULL DEFAULT false,
    released_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX agent_versions_os_arch_idx ON agent_versions (os_family, architecture);

-- ─── Audit ─────────────────────────────────────────────────────────────────
-- See 0002_partitions.sql for the partitioning of audit_events and friends.

CREATE TABLE audit_events (
    id            UUID NOT NULL DEFAULT gen_random_uuid(),
    tenant_id     UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    occurred_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    actor_kind    TEXT NOT NULL,    -- 'admin','device','system'
    actor_id      UUID,
    action        TEXT NOT NULL,    -- e.g. 'application.create'
    resource_kind TEXT,
    resource_id   UUID,
    client_ip     INET,
    user_agent    TEXT,
    before        JSONB,
    after         JSONB,
    prev_hash     BYTEA NOT NULL,
    row_hash      BYTEA NOT NULL,
    PRIMARY KEY (id, occurred_at)
) PARTITION BY RANGE (occurred_at);
CREATE INDEX audit_events_tenant_time_idx ON audit_events (tenant_id, occurred_at DESC);
CREATE INDEX audit_events_action_idx       ON audit_events (action);

-- ─── Device check-ins (high-volume) ───────────────────────────────────────

CREATE TABLE device_checkins (
    id            BIGSERIAL,
    tenant_id     UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    device_id     UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    occurred_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    agent_version TEXT,
    os_build      TEXT,
    client_ip     INET,
    nonce         BYTEA NOT NULL,
    response_policy_version INT,
    duration_ms   INT,
    PRIMARY KEY (id, occurred_at)
) PARTITION BY RANGE (occurred_at);
CREATE INDEX device_checkins_device_time_idx ON device_checkins (device_id, occurred_at DESC);

-- updated_at trigger helper
CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER devices_set_updated_at
    BEFORE UPDATE ON devices
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TRIGGER applications_set_updated_at
    BEFORE UPDATE ON applications
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TRIGGER policies_set_updated_at
    BEFORE UPDATE ON policies
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
