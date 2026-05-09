import { NavLink, Outlet } from 'react-router-dom';
import {
  LayoutDashboard,
  Monitor,
  Package,
  Download,
  Shield,
  CheckSquare,
  Lock,
  Users,
  Zap,
  ScrollText,
  Cog,
  Building2,
  HardDrive,
  UserPlus,
} from 'lucide-react';
import clsx from 'clsx';

const NAV_ITEMS = [
  { to: '/', icon: LayoutDashboard, label: 'Dashboard', end: true },
  { to: '/devices', icon: Monitor, label: 'Devices' },
  { to: '/applications', icon: Package, label: 'Applications' },
  { to: '/updates', icon: Download, label: 'Update rings' },
  { to: '/policies', icon: Shield, label: 'Policies' },
  { to: '/compliance', icon: CheckSquare, label: 'Compliance' },
  { to: '/baselines', icon: Lock, label: 'Security baselines' },
  { to: '/groups', icon: Users, label: 'Groups' },
  { to: '/remote-actions', icon: Zap, label: 'Remote actions' },
  { to: '/audit', icon: ScrollText, label: 'Audit log' },
  { to: '/cdn', icon: HardDrive, label: 'CDN / repository' },
  { to: '/agent', icon: UserPlus, label: 'Agent enrollment' },
  { to: '/settings', icon: Cog, label: 'Settings' },
  { to: '/tenant', icon: Building2, label: 'Tenant' },
];

const DEV_ADMIN_EMAIL =
  (import.meta.env.VITE_DEV_ADMIN_EMAIL as string | undefined) ?? 'admin@local';

export default function Layout() {
  return (
    <div className="flex min-h-screen bg-slate-50 text-slate-800">
      <aside className="w-60 shrink-0 border-r border-slate-200 bg-white">
        <div className="flex h-14 items-center px-4 border-b border-slate-200">
          <span className="font-semibold tracking-tight">USG-UEM</span>
          <span className="ml-2 text-[10px] uppercase rounded bg-slate-100 px-1.5 py-0.5 text-slate-500">
            dev
          </span>
        </div>
        <nav className="p-2 space-y-0.5">
          {NAV_ITEMS.map(({ to, icon: Icon, label, end }) => (
            <NavLink
              key={to}
              to={to}
              end={end}
              className={({ isActive }) =>
                clsx(
                  'flex items-center gap-2 rounded px-2 py-1.5 text-sm transition-colors',
                  isActive
                    ? 'bg-slate-900 text-white'
                    : 'text-slate-600 hover:bg-slate-100',
                )
              }
            >
              <Icon className="h-4 w-4" />
              {label}
            </NavLink>
          ))}
        </nav>
      </aside>

      <div className="flex flex-1 flex-col">
        <header className="flex h-14 items-center justify-between border-b border-slate-200 bg-white px-6">
          <div className="text-sm text-slate-500">Default tenant</div>
          <div className="flex items-center gap-2">
            <span className="text-sm text-slate-600">{DEV_ADMIN_EMAIL}</span>
            <div className="h-7 w-7 rounded-full bg-slate-200 grid place-items-center text-xs font-medium text-slate-700">
              {DEV_ADMIN_EMAIL.slice(0, 1).toUpperCase()}
            </div>
          </div>
        </header>
        <main className="flex-1 overflow-auto p-6">
          <Outlet />
        </main>
      </div>
    </div>
  );
}
