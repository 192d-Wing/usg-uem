import { useMemo, useState, type ReactNode } from 'react';
import { Search, Download } from 'lucide-react';

export interface Column<Row> {
  key: string;
  header: string;
  accessor: (row: Row) => ReactNode;
  csv?: (row: Row) => string;
  width?: string;
}

interface Props<Row> {
  rows: Row[];
  columns: Column<Row>[];
  rowKey: (row: Row) => string;
  search?: (row: Row) => string;
  searchPlaceholder?: string;
  empty?: ReactNode;
  pageSize?: number;
  csvFilename?: string;
  loading?: boolean;
  onRowClick?: (row: Row) => void;
}

export default function DataTable<Row>({
  rows,
  columns,
  rowKey,
  search,
  searchPlaceholder = 'Filter…',
  empty = 'No data',
  pageSize = 25,
  csvFilename,
  loading = false,
  onRowClick,
}: Props<Row>) {
  const [query, setQuery] = useState('');
  const [page, setPage] = useState(0);

  const filtered = useMemo(() => {
    if (!query || !search) return rows;
    const q = query.toLowerCase();
    return rows.filter((r) => search(r).toLowerCase().includes(q));
  }, [rows, query, search]);

  const pageCount = Math.max(1, Math.ceil(filtered.length / pageSize));
  const safePage = Math.min(page, pageCount - 1);
  const view = filtered.slice(safePage * pageSize, (safePage + 1) * pageSize);

  function exportCsv() {
    if (!csvFilename) return;
    const header = columns.map((c) => csvCell(c.header)).join(',');
    const lines = filtered.map((r) =>
      columns.map((c) => csvCell(c.csv ? c.csv(r) : String(c.accessor(r) ?? ''))).join(','),
    );
    const blob = new Blob([[header, ...lines].join('\n')], { type: 'text/csv' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = csvFilename;
    a.click();
    URL.revokeObjectURL(url);
  }

  return (
    <div className="rounded border border-slate-200 bg-white">
      <div className="flex items-center gap-3 border-b border-slate-200 px-3 py-2">
        {search && (
          <div className="relative flex-1 max-w-sm">
            <Search className="pointer-events-none absolute left-2 top-1/2 -translate-y-1/2 h-4 w-4 text-slate-400" />
            <input
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setPage(0);
              }}
              placeholder={searchPlaceholder}
              className="w-full rounded border border-slate-300 bg-white py-1 pl-7 pr-2 text-sm outline-none focus:border-slate-500"
            />
          </div>
        )}
        <div className="ml-auto text-xs text-slate-500">
          {filtered.length} {filtered.length === 1 ? 'row' : 'rows'}
        </div>
        {csvFilename && (
          <button
            onClick={exportCsv}
            className="inline-flex items-center gap-1 rounded border border-slate-300 px-2 py-1 text-xs text-slate-700 hover:bg-slate-50"
          >
            <Download className="h-3 w-3" />
            CSV
          </button>
        )}
      </div>

      <div className="overflow-x-auto">
        <table className="w-full text-sm">
          <thead className="bg-slate-50 text-left text-xs uppercase text-slate-500">
            <tr>
              {columns.map((c) => (
                <th
                  key={c.key}
                  style={c.width ? { width: c.width } : undefined}
                  className="px-3 py-2 font-medium"
                >
                  {c.header}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {loading ? (
              <tr>
                <td colSpan={columns.length} className="px-3 py-8 text-center text-slate-400">
                  Loading…
                </td>
              </tr>
            ) : view.length === 0 ? (
              <tr>
                <td colSpan={columns.length} className="px-3 py-8 text-center text-slate-400">
                  {empty}
                </td>
              </tr>
            ) : (
              view.map((row) => (
                <tr
                  key={rowKey(row)}
                  onClick={onRowClick ? () => onRowClick(row) : undefined}
                  className={
                    onRowClick
                      ? 'cursor-pointer border-t border-slate-100 hover:bg-slate-50'
                      : 'border-t border-slate-100'
                  }
                >
                  {columns.map((c) => (
                    <td key={c.key} className="px-3 py-2">
                      {c.accessor(row)}
                    </td>
                  ))}
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>

      {pageCount > 1 && (
        <div className="flex items-center justify-between border-t border-slate-200 px-3 py-2 text-xs text-slate-500">
          <span>
            Page {safePage + 1} of {pageCount}
          </span>
          <div className="flex gap-1">
            <button
              onClick={() => setPage((p) => Math.max(0, p - 1))}
              disabled={safePage === 0}
              className="rounded border border-slate-300 px-2 py-0.5 disabled:opacity-50"
            >
              Prev
            </button>
            <button
              onClick={() => setPage((p) => Math.min(pageCount - 1, p + 1))}
              disabled={safePage >= pageCount - 1}
              className="rounded border border-slate-300 px-2 py-0.5 disabled:opacity-50"
            >
              Next
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

function csvCell(s: string): string {
  if (/[",\n]/.test(s)) return `"${s.replace(/"/g, '""')}"`;
  return s;
}
