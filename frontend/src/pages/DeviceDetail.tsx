import { useQuery } from '@tanstack/react-query';
import { Link, useParams } from 'react-router-dom';
import { ChevronLeft } from 'lucide-react';
import { api } from '@/api/client';
import PageHeader from '@/components/PageHeader';
import ErrorBox from '@/components/ErrorBox';

export default function DeviceDetail() {
  const { id = '' } = useParams();
  const q = useQuery({ queryKey: ['device', id], queryFn: () => api.getDevice(id) });

  return (
    <>
      <Link
        to="/devices"
        className="inline-flex items-center gap-1 text-sm text-slate-500 hover:text-slate-700 mb-3"
      >
        <ChevronLeft className="h-4 w-4" /> Back to devices
      </Link>

      <PageHeader title={q.data?.hostname ?? id} subtitle={q.data?.serial_number ?? '—'} />

      {q.error && <ErrorBox error={q.error} />}
      {q.data && (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <Card title="Identity">
            <Field label="Device ID" value={q.data.id} mono />
            <Field label="Tenant" value={q.data.tenant_id} mono />
            <Field label="Hostname" value={q.data.hostname} />
            <Field label="Serial" value={q.data.serial_number ?? '—'} />
          </Card>

          <Card title="Platform">
            <Field label="OS" value={`${q.data.os_family} ${q.data.os_version ?? ''}`.trim()} />
            <Field label="Build" value={q.data.os_build ?? '—'} />
            <Field label="Agent" value={q.data.agent_version ?? '—'} />
            <Field label="Last check-in" value={q.data.last_checkin_at ?? 'never'} />
          </Card>

          <Card title="Compliance">
            <Field label="State" value={q.data.compliance_state ?? 'unknown'} />
            <Field label="Retired" value={q.data.is_retired ? 'yes' : 'no'} />
          </Card>

          <Card title="Inventory">
            <p className="text-sm text-slate-500">
              Detailed inventory + deployment timeline will land here once the
              backend exposes per-device list endpoints (M4 follow-up).
            </p>
          </Card>
        </div>
      )}
    </>
  );
}

function Card({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div className="rounded border border-slate-200 bg-white p-4">
      <h3 className="text-xs uppercase text-slate-500 mb-3">{title}</h3>
      <div className="space-y-2">{children}</div>
    </div>
  );
}

function Field({ label, value, mono }: { label: string; value: string; mono?: boolean }) {
  return (
    <div className="flex justify-between gap-4 text-sm">
      <span className="text-slate-500">{label}</span>
      <span className={mono ? 'font-mono text-xs text-slate-700' : 'text-slate-800'}>
        {value}
      </span>
    </div>
  );
}
