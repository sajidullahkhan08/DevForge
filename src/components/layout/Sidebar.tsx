import { NavLink, useLocation } from 'react-router-dom';
import { Hammer, PanelLeftClose, PanelLeftOpen } from 'lucide-react';

import { useQueueSnapshot } from '@/hooks/useDevForge';
import { isActiveRoute, NAV_GROUPS } from '@/lib/navigation';
import { cn } from '@/lib/utils';
import { useAppStore } from '@/store/appStore';

export function Sidebar() {
  const collapsed = useAppStore((state) => state.sidebarCollapsed);
  const toggleSidebar = useAppStore((state) => state.toggleSidebar);
  const location = useLocation();
  const { data: queue } = useQueueSnapshot();

  const activeCount = queue
    ? queue.items.filter((item) => item.state === 'pending' || item.state === 'running').length
    : 0;
  const failedCount = queue ? queue.items.filter((item) => item.state === 'failed').length : 0;

  return (
    <aside
      aria-label="Primary navigation"
      className={cn(
        'flex h-full shrink-0 flex-col border-r border-border bg-sidebar transition-[width] duration-200',
        collapsed ? 'w-16' : 'w-56',
      )}
    >
      <div
        className={cn(
          'flex h-16 items-center gap-2.5 border-b border-border px-4',
          collapsed && 'justify-center px-0',
        )}
      >
        <div className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-accent text-accent-fg shadow-sm">
          <Hammer className="size-4" aria-hidden="true" />
        </div>
        {!collapsed ? (
          <div className="min-w-0">
            <p className="truncate text-sm font-bold tracking-tight text-fg">DevForge</p>
            <p className="truncate text-xs text-muted">Rust Edition</p>
          </div>
        ) : null}
      </div>

      <nav className="flex-1 space-y-4 overflow-y-auto px-2 py-3">
        {NAV_GROUPS.map((group) => (
          <div key={group.label}>
            {!collapsed ? (
              <p className="px-2.5 pb-1.5 text-xs font-semibold tracking-wider text-muted uppercase">
                {group.label}
              </p>
            ) : null}
            <ul className="space-y-0.5">
              {group.items.map((item) => {
                const active = isActiveRoute(location.pathname, item.to);
                const Icon = item.icon;
                const badge =
                  item.to === '/queue'
                    ? activeCount > 0
                      ? { text: String(activeCount), tone: 'accent' as const }
                      : failedCount > 0
                        ? { text: String(failedCount), tone: 'danger' as const }
                        : null
                    : null;
                return (
                  <li key={item.to}>
                    <NavLink
                      to={item.to}
                      end={item.to === '/'}
                      title={collapsed ? item.label : undefined}
                      className={cn(
                        'group relative flex items-center gap-2.5 rounded-lg px-2.5 py-2 text-sm font-medium transition-colors focus-visible:ring-2 focus-visible:ring-accent/60 focus-visible:outline-none',
                        collapsed && 'justify-center px-0',
                        active
                          ? 'bg-accent-soft text-accent'
                          : 'text-muted hover:bg-surface-2 hover:text-fg',
                      )}
                    >
                      {active ? (
                        <span
                          className="absolute top-1/2 left-0 h-4 w-0.5 -translate-y-1/2 rounded-r bg-accent"
                          aria-hidden="true"
                        />
                      ) : null}
                      <Icon className="size-4 shrink-0" aria-hidden="true" />
                      {!collapsed ? <span className="flex-1 truncate">{item.label}</span> : null}
                      {badge ? (
                        <span
                          className={cn(
                            'flex items-center justify-center rounded-full text-xs leading-none font-semibold',
                            collapsed
                              ? 'absolute top-0.5 right-0.5 h-4 min-w-4 px-1'
                              : 'h-5 min-w-5 px-1.5',
                            badge.tone === 'accent'
                              ? 'bg-accent text-accent-fg'
                              : 'bg-danger text-white',
                          )}
                        >
                          {badge.text}
                        </span>
                      ) : null}
                    </NavLink>
                  </li>
                );
              })}
            </ul>
          </div>
        ))}
      </nav>

      <div className="border-t border-border p-2">
        <button
          type="button"
          onClick={toggleSidebar}
          aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
          title={`${collapsed ? 'Expand' : 'Collapse'} sidebar (Ctrl+B)`}
          className={cn(
            'flex w-full cursor-pointer items-center gap-2 rounded-lg px-2.5 py-2 text-xs font-medium text-muted transition-colors hover:bg-surface-2 hover:text-fg focus-visible:ring-2 focus-visible:ring-accent/60 focus-visible:outline-none',
            collapsed && 'justify-center px-0',
          )}
        >
          {collapsed ? (
            <PanelLeftOpen className="size-4" aria-hidden="true" />
          ) : (
            <>
              <PanelLeftClose className="size-4" aria-hidden="true" />
              <span>Collapse</span>
              <kbd className="ml-auto rounded border border-border bg-surface-2 px-1 text-xs text-muted">
                Ctrl+B
              </kbd>
            </>
          )}
        </button>
      </div>
    </aside>
  );
}
