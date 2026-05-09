import { Route, Routes } from 'react-router-dom';
import Layout from '@/layout/Layout';
import Dashboard from '@/pages/Dashboard';
import Devices from '@/pages/Devices';
import DeviceDetail from '@/pages/DeviceDetail';
import Applications from '@/pages/Applications';
import Audit from '@/pages/Audit';
import AgentEnrollment from '@/pages/AgentEnrollment';
import ComingSoon from '@/pages/ComingSoon';

export default function App() {
  return (
    <Routes>
      <Route element={<Layout />}>
        <Route index element={<Dashboard />} />
        <Route path="devices" element={<Devices />} />
        <Route path="devices/:id" element={<DeviceDetail />} />
        <Route path="applications" element={<Applications />} />
        <Route path="audit" element={<Audit />} />
        <Route path="agent" element={<AgentEnrollment />} />

        {/* Pages tracked under M4 follow-ups + later milestones */}
        <Route
          path="updates"
          element={
            <ComingSoon
              title="Update rings"
              milestone="M4 follow-up + M2 (upstream sync)"
              description="Ring catalog, KB approvals, and per-device update status."
            />
          }
        />
        <Route
          path="policies"
          element={
            <ComingSoon
              title="Policies"
              milestone="M4 follow-up"
              description="Versioned signed policy bundles and assignment wizard."
            />
          }
        />
        <Route
          path="compliance"
          element={
            <ComingSoon
              title="Compliance"
              milestone="M4 follow-up"
              description="Policy pass/fail rollup with drill-down per finding."
            />
          }
        />
        <Route
          path="baselines"
          element={
            <ComingSoon
              title="Security baselines"
              milestone="M4 follow-up"
              description="CIS / STIG / Microsoft baselines as policy presets."
            />
          }
        />
        <Route
          path="groups"
          element={
            <ComingSoon
              title="Groups"
              milestone="M4 follow-up"
              description="Static membership and dynamic-rule groups (DSL TBD)."
            />
          }
        />
        <Route
          path="remote-actions"
          element={
            <ComingSoon
              title="Remote actions"
              milestone="M4 follow-up"
              description="Issue actions (lock, wipe, collect_diagnostics) and watch results."
            />
          }
        />
        <Route
          path="cdn"
          element={
            <ComingSoon
              title="CDN / repository"
              milestone="M4 follow-up"
              description="Object-store endpoints, mirror tiers, and presign settings."
            />
          }
        />
        <Route
          path="settings"
          element={
            <ComingSoon
              title="Settings"
              milestone="M4 follow-up"
              description="Per-user preferences and API tokens."
            />
          }
        />
        <Route
          path="tenant"
          element={
            <ComingSoon
              title="Tenant"
              milestone="M4 follow-up"
              description="Tenant-wide settings, RBAC roles, and SSO/OIDC."
            />
          }
        />

        <Route
          path="*"
          element={
            <ComingSoon
              title="Not found"
              description="The page you tried to reach doesn't exist."
            />
          }
        />
      </Route>
    </Routes>
  );
}
