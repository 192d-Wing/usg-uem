import { useState } from 'react';
import { useMutation } from '@tanstack/react-query';
import { Copy, Check } from 'lucide-react';
import { api } from '@/api/client';
import PageHeader from '@/components/PageHeader';
import ErrorBox from '@/components/ErrorBox';

const SEED_PROFILE_ID = '00000000-0000-0000-0000-0000000000c1';

export default function AgentEnrollment() {
  const [copied, setCopied] = useState(false);
  const m = useMutation({
    mutationFn: () => api.mintEnrollmentToken(SEED_PROFILE_ID),
  });

  const cmd = m.data
    ? `uem-agent enroll \\\n  --server http://127.0.0.1:8080 \\\n  --token ${m.data.token}`
    : '';

  return (
    <>
      <PageHeader
        title="Agent enrollment"
        subtitle="Mint a one-time token for the seeded Windows enrollment profile."
      />

      <div className="rounded border border-slate-200 bg-white p-4 max-w-2xl">
        <p className="text-sm text-slate-600">
          Tokens are single-use by default. Once an agent enrolls, the
          profile's <code className="bg-slate-100 px-1 rounded text-xs">used_count</code>{' '}
          increments and the token cannot be replayed.
        </p>

        <button
          onClick={() => m.mutate()}
          disabled={m.isPending}
          className="mt-3 rounded bg-slate-900 text-white px-3 py-1.5 text-sm disabled:opacity-50"
        >
          {m.isPending ? 'Minting…' : 'Mint token'}
        </button>

        {m.error && <div className="mt-3"><ErrorBox error={m.error} /></div>}
        {m.data && (
          <div className="mt-4 space-y-3">
            <div>
              <div className="text-xs uppercase text-slate-500 mb-1">Token</div>
              <code className="block bg-slate-50 border border-slate-200 rounded px-2 py-1.5 text-xs font-mono break-all text-slate-700">
                {m.data.token}
              </code>
            </div>
            <div>
              <div className="text-xs uppercase text-slate-500 mb-1">Expires</div>
              <span className="text-sm">{new Date(m.data.expires_at).toLocaleString()}</span>
            </div>
            <div>
              <div className="flex items-center justify-between mb-1">
                <span className="text-xs uppercase text-slate-500">Run on the target host</span>
                <button
                  onClick={() => {
                    navigator.clipboard.writeText(cmd);
                    setCopied(true);
                    setTimeout(() => setCopied(false), 1200);
                  }}
                  className="inline-flex items-center gap-1 text-xs text-slate-500 hover:text-slate-700"
                >
                  {copied ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                  {copied ? 'Copied' : 'Copy'}
                </button>
              </div>
              <pre className="bg-slate-900 text-slate-100 rounded p-3 text-xs whitespace-pre-wrap break-all">
                {cmd}
              </pre>
            </div>
          </div>
        )}
      </div>
    </>
  );
}
