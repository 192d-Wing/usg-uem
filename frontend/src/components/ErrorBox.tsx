import { ApiError } from '@/api/client';

export default function ErrorBox({ error }: { error: unknown }) {
  let title = 'Request failed';
  let detail: string | undefined;
  let status: number | undefined;

  if (error instanceof ApiError) {
    status = error.status;
    const body = error.body as { title?: string; detail?: string };
    title = body?.title ?? title;
    detail = body?.detail;
  } else if (error instanceof Error) {
    detail = error.message;
  }

  return (
    <div className="rounded border border-red-200 bg-red-50 p-3 text-sm text-red-900">
      <div className="font-medium">
        {status ? `${status} — ` : ''}
        {title}
      </div>
      {detail && <div className="mt-1 text-xs text-red-800">{detail}</div>}
    </div>
  );
}
