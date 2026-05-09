import { useQuery } from '@tanstack/react-query';
import { useNavigate } from 'react-router-dom';
import { api, type Schemas } from '@/api/client';
import DataTable, { type Column } from '@/components/DataTable';
import PageHeader from '@/components/PageHeader';
import ErrorBox from '@/components/ErrorBox';

type Device = Schemas['DeviceSummary'];

const columns: Column<Device>[] = [
  {
    key: 'hostname',
    header: 'Hostname',
    accessor: (d) => <span className="font-medium text-slate-900">{d.hostname}</span>,
    csv: (d) => d.hostname,
  },
  { key: 'serial', header: 'Serial', accessor: (d) => d.serial_number, csv: (d) => d.serial_number ?? '' },
  { key: 'os', header: 'OS', accessor: (d) => `${d.os_family} ${d.os_version ?? ''}`.trim(), csv: (d) => d.os_family ?? '' },
  { key: 'agent', header: 'Agent', accessor: (d) => d.agent_version ?? '—', csv: (d) => d.agent_version ?? '' },
  {
    key: 'compliance',
    header: 'Compliance',
    accessor: (d) => <ComplianceBadge value={d.compliance_state ?? 'unknown'} />,
    csv: (d) => d.compliance_state ?? 'unknown',
  },
  {
    key: 'last_checkin',
    header: 'Last check-in',
    accessor: (d) =>
      d.last_checkin_at ? new Date(d.last_checkin_at).toLocaleString() : 'never',
    csv: (d) => d.last_checkin_at ?? '',
  },
];

export default function Devices() {
  const nav = useNavigate();
  const q = useQuery({ queryKey: ['devices'], queryFn: () => api.listDevices() });

  return (
    <>
      <PageHeader title="Devices" subtitle="Enrolled endpoints for the current tenant." />
      {q.error && <div className="mb-4"><ErrorBox error={q.error} /></div>}
      <DataTable
        rows={q.data ?? []}
        columns={columns}
        rowKey={(d) => d.id}
        search={(d) => `${d.hostname} ${d.serial_number ?? ''} ${d.os_family ?? ''}`}
        searchPlaceholder="Search hostname or serial…"
        loading={q.isLoading}
        csvFilename="devices.csv"
        onRowClick={(d) => nav(`/devices/${d.id}`)}
        empty={
          <span>
            No devices yet — enroll one with{' '}
            <code className="bg-slate-100 px-1 rounded">uem-agent enroll</code>.
          </span>
        }
      />
    </>
  );
}

function ComplianceBadge({ value }: { value: string }) {
  const cls =
    value === 'compliant'
      ? 'bg-emerald-100 text-emerald-700'
      : value === 'non_compliant'
      ? 'bg-red-100 text-red-700'
      : 'bg-slate-100 text-slate-600';
  return <span className={`rounded px-1.5 py-0.5 text-xs ${cls}`}>{value}</span>;
}
