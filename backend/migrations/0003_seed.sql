-- Local-dev seed data. Skipped in production via APP_ENV check at runtime.
--
-- Creates:
--   * one tenant ('default')
--   * built-in roles + a small set of permissions
--   * one admin user ('admin@local')
--   * an enrollment profile for Windows
--   * a default Windows update ring set (pilot/early/broad/critical)

INSERT INTO tenants (id, slug, display_name, classification)
VALUES ('00000000-0000-0000-0000-000000000001', 'default', 'Default Tenant', 'unclassified')
ON CONFLICT (slug) DO NOTHING;

-- Permissions (codes only; descriptions in admin UI)
INSERT INTO permissions (code, description) VALUES
    ('devices:read',          'View devices and inventory'),
    ('devices:write',         'Modify devices, retire, run remote actions'),
    ('applications:read',     'View applications and packages'),
    ('applications:write',    'Create/update applications and packages'),
    ('applications:assign',   'Manage application assignments'),
    ('policies:read',         'View policies'),
    ('policies:write',        'Create/update policies'),
    ('policies:assign',       'Manage policy assignments'),
    ('updates:read',          'View update catalog and rings'),
    ('updates:write',         'Manage update rings and approvals'),
    ('audit:read',            'Search audit events'),
    ('admin:secrets',         'Manage roles, tokens, secrets'),
    ('enrollment:write',      'Create enrollment profiles and tokens')
ON CONFLICT (code) DO NOTHING;

-- Built-in roles
INSERT INTO roles (id, tenant_id, name, description, is_builtin) VALUES
    ('00000000-0000-0000-0000-0000000000a1', NULL, 'superadmin', 'Tenant superadmin',         true),
    ('00000000-0000-0000-0000-0000000000a2', NULL, 'admin',      'Tenant administrator',      true),
    ('00000000-0000-0000-0000-0000000000a3', NULL, 'app-admin',  'Application administrator', true),
    ('00000000-0000-0000-0000-0000000000a4', NULL, 'policy-admin','Policy administrator',     true),
    ('00000000-0000-0000-0000-0000000000a5', NULL, 'update-admin','Update administrator',     true),
    ('00000000-0000-0000-0000-0000000000a6', NULL, 'helpdesk',   'Helpdesk operator',         true),
    ('00000000-0000-0000-0000-0000000000a7', NULL, 'auditor',    'Read-only auditor',         true)
ON CONFLICT DO NOTHING;

-- superadmin / admin: all permissions
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r CROSS JOIN permissions p
WHERE r.name IN ('superadmin','admin')
ON CONFLICT DO NOTHING;

-- app-admin
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r JOIN permissions p ON p.code IN
    ('devices:read','applications:read','applications:write','applications:assign','audit:read')
WHERE r.name = 'app-admin'
ON CONFLICT DO NOTHING;

-- policy-admin
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r JOIN permissions p ON p.code IN
    ('devices:read','policies:read','policies:write','policies:assign','audit:read')
WHERE r.name = 'policy-admin'
ON CONFLICT DO NOTHING;

-- update-admin
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r JOIN permissions p ON p.code IN
    ('devices:read','updates:read','updates:write','audit:read')
WHERE r.name = 'update-admin'
ON CONFLICT DO NOTHING;

-- helpdesk
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r JOIN permissions p ON p.code IN
    ('devices:read','devices:write','applications:read','policies:read','updates:read')
WHERE r.name = 'helpdesk'
ON CONFLICT DO NOTHING;

-- auditor
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r JOIN permissions p ON p.code LIKE '%:read'
WHERE r.name = 'auditor'
ON CONFLICT DO NOTHING;

-- Local dev admin user
INSERT INTO users (id, tenant_id, email, display_name, oidc_subject)
VALUES (
    '00000000-0000-0000-0000-0000000000b1',
    '00000000-0000-0000-0000-000000000001',
    'admin@local',
    'Local Admin',
    'dev-local-admin'
)
ON CONFLICT (tenant_id, email) DO NOTHING;

INSERT INTO user_roles (user_id, role_id) VALUES
    ('00000000-0000-0000-0000-0000000000b1', '00000000-0000-0000-0000-0000000000a1')
ON CONFLICT DO NOTHING;

-- Default Windows enrollment profile
INSERT INTO enrollment_profiles (id, tenant_id, name, os_family, naming_template)
VALUES (
    '00000000-0000-0000-0000-0000000000c1',
    '00000000-0000-0000-0000-000000000001',
    'Windows Default',
    'windows',
    'USG-{{serial}}'
)
ON CONFLICT (tenant_id, name) DO NOTHING;

-- Default update rings
INSERT INTO update_rings (tenant_id, name, kind, quality_deferral_days, feature_deferral_days) VALUES
    ('00000000-0000-0000-0000-000000000001', 'Pilot',           'pilot',    0,   0),
    ('00000000-0000-0000-0000-000000000001', 'Early Adopters',  'early',    3,  14),
    ('00000000-0000-0000-0000-000000000001', 'Broad Production','broad',    7,  30),
    ('00000000-0000-0000-0000-000000000001', 'Critical Systems','critical',14,  90)
ON CONFLICT (tenant_id, name) DO NOTHING;

-- Default CDN: an internal mirror pointing at MinIO for dev
INSERT INTO cdn_locations (tenant_id, name, kind, base_url, region, priority)
VALUES (
    NULL,
    'dev-minio',
    'internal_mirror',
    'http://localhost:9000/uem-packages',
    'local',
    100
)
ON CONFLICT DO NOTHING;
