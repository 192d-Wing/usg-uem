import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useForm } from 'react-hook-form';
import { Plus } from 'lucide-react';
import { api, type Schemas } from '@/api/client';
import DataTable, { type Column } from '@/components/DataTable';
import PageHeader from '@/components/PageHeader';
import ErrorBox from '@/components/ErrorBox';

type App = Schemas['ApplicationDto'];
type CreateReq = Schemas['CreateApplicationRequest'];

const columns: Column<App>[] = [
  { key: 'name', header: 'Name', accessor: (a) => <span className="font-medium">{a.name}</span>, csv: (a) => a.name },
  { key: 'publisher', header: 'Publisher', accessor: (a) => a.publisher ?? '—', csv: (a) => a.publisher ?? '' },
  { key: 'category', header: 'Category', accessor: (a) => a.category ?? '—', csv: (a) => a.category ?? '' },
  {
    key: 'archived',
    header: 'Archived',
    accessor: (a) => (a.is_archived ? 'yes' : ''),
    csv: (a) => (a.is_archived ? 'yes' : ''),
  },
  {
    key: 'created',
    header: 'Created',
    accessor: (a) => new Date(a.created_at).toLocaleDateString(),
    csv: (a) => a.created_at,
  },
];

export default function Applications() {
  const [open, setOpen] = useState(false);
  const q = useQuery({ queryKey: ['applications'], queryFn: () => api.listApplications() });

  return (
    <>
      <PageHeader
        title="Applications"
        subtitle="Catalog of deployable applications."
        actions={
          <button
            onClick={() => setOpen(true)}
            className="inline-flex items-center gap-1.5 rounded bg-slate-900 text-white px-3 py-1.5 text-sm hover:bg-slate-800"
          >
            <Plus className="h-4 w-4" />
            New application
          </button>
        }
      />
      {q.error && <div className="mb-4"><ErrorBox error={q.error} /></div>}
      <DataTable
        rows={q.data ?? []}
        columns={columns}
        rowKey={(a) => a.id}
        search={(a) => `${a.name} ${a.publisher ?? ''} ${a.category ?? ''}`}
        searchPlaceholder="Search name, publisher…"
        loading={q.isLoading}
        csvFilename="applications.csv"
      />
      {open && <CreateApplicationDialog onClose={() => setOpen(false)} />}
    </>
  );
}

function CreateApplicationDialog({ onClose }: { onClose: () => void }) {
  const qc = useQueryClient();
  const { register, handleSubmit, formState: { errors, isSubmitting } } = useForm<CreateReq>();
  const m = useMutation({
    mutationFn: (req: CreateReq) => api.createApplication(req),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['applications'] });
      onClose();
    },
  });

  return (
    <div className="fixed inset-0 bg-slate-900/50 grid place-items-center p-4 z-50">
      <div className="bg-white rounded shadow-lg w-full max-w-md">
        <div className="px-4 py-3 border-b border-slate-200">
          <h2 className="font-semibold">New application</h2>
        </div>
        <form
          onSubmit={handleSubmit((data) => m.mutate(data))}
          className="px-4 py-4 space-y-3"
        >
          <Input label="Name" required {...register('name', { required: 'required' })} error={errors.name?.message} />
          <Input label="Publisher" {...register('publisher')} />
          <Input label="Category" {...register('category')} />
          <Textarea label="Description" {...register('description')} />
          {m.error && <ErrorBox error={m.error} />}
          <div className="flex justify-end gap-2 pt-2">
            <button type="button" onClick={onClose} className="rounded border border-slate-300 px-3 py-1.5 text-sm">
              Cancel
            </button>
            <button
              type="submit"
              disabled={isSubmitting || m.isPending}
              className="rounded bg-slate-900 text-white px-3 py-1.5 text-sm disabled:opacity-50"
            >
              {m.isPending ? 'Creating…' : 'Create'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

const Input = ({ label, error, ...rest }: React.InputHTMLAttributes<HTMLInputElement> & { label: string; error?: string }) => (
  <label className="block">
    <span className="block text-xs font-medium text-slate-600 mb-1">{label}</span>
    <input
      {...rest}
      className="block w-full rounded border border-slate-300 px-2 py-1 text-sm outline-none focus:border-slate-500"
    />
    {error && <span className="text-xs text-red-600">{error}</span>}
  </label>
);

const Textarea = ({ label, ...rest }: React.TextareaHTMLAttributes<HTMLTextAreaElement> & { label: string }) => (
  <label className="block">
    <span className="block text-xs font-medium text-slate-600 mb-1">{label}</span>
    <textarea
      {...rest}
      rows={3}
      className="block w-full rounded border border-slate-300 px-2 py-1 text-sm outline-none focus:border-slate-500"
    />
  </label>
);
