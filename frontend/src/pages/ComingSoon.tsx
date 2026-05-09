import { Construction } from 'lucide-react';
import PageHeader from '@/components/PageHeader';

interface Props {
  title: string;
  milestone?: string;
  description?: string;
}

export default function ComingSoon({ title, milestone, description }: Props) {
  return (
    <>
      <PageHeader title={title} />
      <div className="rounded border border-dashed border-slate-300 bg-white p-12 grid place-items-center text-center">
        <Construction className="h-10 w-10 text-slate-400 mb-3" />
        <p className="text-sm font-medium text-slate-700">Not implemented yet</p>
        {description && <p className="text-xs text-slate-500 mt-1 max-w-md">{description}</p>}
        {milestone && (
          <p className="text-xs text-slate-400 mt-2">Tracked in {milestone}.</p>
        )}
      </div>
    </>
  );
}
