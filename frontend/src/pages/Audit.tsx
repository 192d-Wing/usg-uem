import { useQuery } from '@tanstack/react-query';
import { api, type Schemas } from '@/api/client';
import DataTable, { type Column } from '@/components/DataTable';
import PageHeader from '@/components/PageHeader';
import ErrorBox from '@/components/ErrorBox';

type Event = Schemas['AuditEventDto'];

const columns: Column<Event>[] = [
  {
    key: 'time',
    header: 'When',
    accessor: (e) => new Date(e.occurred_at).toLocaleString(),
    csv: (e) => e.occurred_at,
    width: '180px',
  },
  {
    key: 'action',
    header: 'Action',
    accessor: (e) => <code className="text-xs bg-slate-100 rounded px-1.5 py-0.5">{e.action}</code>,
    csv: (e) => e.action,
  },
  {
    key: 'resource',
    header: 'Resource',
    accessor: (e) => `${e.resource_kind ?? ''}${e.resource_id ? ` ${e.resource_id}` : ''}`,
    csv: (e) => `${e.resource_kind ?? ''} ${e.resource_id ?? ''}`,
  },
  {
    key: 'actor',
    header: 'Actor',
    accessor: (e) => `${e.actor_kind} ${e.actor_id ?? ''}`,
    csv: (e) => `${e.actor_kind} ${e.actor_id ?? ''}`,
  },
];

export default function Audit() {
  const q = useQuery({
    queryKey: ['audit', { limit: 200 }],
    queryFn: () => api.searchAudit({ limit: 200 }),
  });

  return (
    <>
      <PageHeader
        title="Audit log"
        subtitle="Hash-chained activity from the api-server. Newest first."
      />
      {q.error && <div className="mb-4"><ErrorBox error={q.error} /></div>}
      <DataTable
        rows={q.data ?? []}
        columns={columns}
        rowKey={(e) => e.id}
        search={(e) => `${e.action} ${e.resource_kind ?? ''} ${e.actor_kind}`}
        searchPlaceholder="Filter by action, resource, actor…"
        loading={q.isLoading}
        csvFilename="audit.csv"
        pageSize={50}
      />
    </>
  );
}
