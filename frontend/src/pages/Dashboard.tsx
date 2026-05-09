import { useQuery } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import { api } from '@/api/client';
import PageHeader from '@/components/PageHeader';

export default function Dashboard() {
  const devices = useQuery({ queryKey: ['devices'], queryFn: () => api.listDevices() });
  const apps = useQuery({ queryKey: ['applications'], queryFn: () => api.listApplications() });
  const audit = useQuery({
    queryKey: ['audit', { limit: 10 }],
    queryFn: () => api.searchAudit({ limit: 10 }),
  });

  return (
    <>
      <PageHeader
        title="Dashboard"
        subtitle="Live counts pulled from the api-server."
      />

      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <Stat label="Devices" value={devices.data?.length} loading={devices.isLoading} link="/devices" />
        <Stat label="Applications" value={apps.data?.length} loading={apps.isLoading} link="/applications" />
        <Stat label="Recent audit events" value={audit.data?.length} loading={audit.isLoading} link="/audit" />
        <Stat label="Compliance" value="—" loading={false} />
      </div>

      <section className="mt-8">
        <h2 className="text-sm font-semibold uppercase text-slate-500 mb-2">
          Recent audit events
        </h2>
        <div className="rounded border border-slate-200 bg-white">
          {audit.data?.length === 0 && (
            <div className="px-3 py-6 text-sm text-slate-400 text-center">
              No audit events yet. Mint an enrollment token to see activity here.
            </div>
          )}
          <ul className="divide-y divide-slate-100">
            {audit.data?.slice(0, 8).map((e) => (
              <li key={e.id} className="px-3 py-2 text-sm flex items-center gap-3">
                <code className="text-xs bg-slate-100 rounded px-1.5 py-0.5 text-slate-700">
                  {e.action}
                </code>
                <span className="text-slate-600">{e.resource_kind ?? '—'}</span>
                <span className="ml-auto text-xs text-slate-400">
                  {new Date(e.occurred_at).toLocaleString()}
                </span>
              </li>
            ))}
          </ul>
        </div>
      </section>
    </>
  );
}

interface StatProps {
  label: string;
  value: number | string | undefined;
  loading: boolean;
  link?: string;
}

function Stat({ label, value, loading, link }: StatProps) {
  const inner = (
    <div className="rounded border border-slate-200 bg-white p-4 hover:border-slate-300 transition-colors">
      <div className="text-xs uppercase text-slate-500">{label}</div>
      <div className="mt-1 text-2xl font-semibold text-slate-900">
        {loading ? '…' : value ?? '—'}
      </div>
    </div>
  );
  return link ? <Link to={link}>{inner}</Link> : inner;
}
