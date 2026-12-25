import {
  FolderGit2,
  History,
  Layers,
  LayoutDashboard,
  ListTodo,
  Package,
  Search,
  Settings,
  SlidersHorizontal,
  type LucideIcon,
} from 'lucide-react';

export interface NavItem {
  to: string;
  label: string;
  icon: LucideIcon;
  title: string;
  description: string;
}

export interface NavGroup {
  label: string;
  items: NavItem[];
}

export const NAV_GROUPS: NavGroup[] = [
  {
    label: 'Overview',
    items: [
      {
        to: '/',
        label: 'Dashboard',
        icon: LayoutDashboard,
        title: 'Dashboard',
        description: 'System health, installed tools, updates and recent activity at a glance.',
      },
    ],
  },
  {
    label: 'Packages',
    items: [
      {
        to: '/discover',
        label: 'Discover',
        icon: Search,
        title: 'Discover',
        description: 'Search the curated catalogue of developer tools and runtimes.',
      },
      {
        to: '/installed',
        label: 'Installed',
        icon: Package,
        title: 'Installed Software',
        description: 'Verify, update or uninstall tools managed by DevForge.',
      },
      {
        to: '/profiles',
        label: 'Profiles',
        icon: Layers,
        title: 'Profiles',
        description: 'Install a complete toolchain with a single curated bundle.',
      },
      {
        to: '/projects',
        label: 'Projects',
        icon: FolderGit2,
        title: 'Projects',
        description: 'Pin tool versions per project and generate activation scripts.',
      },
    ],
  },
  {
    label: 'Operations',
    items: [
      {
        to: '/queue',
        label: 'Queue',
        icon: ListTodo,
        title: 'Install Queue',
        description: 'Monitor and control the serialized installation queue.',
      },
      {
        to: '/environment',
        label: 'Environment',
        icon: SlidersHorizontal,
        title: 'Environment Variables',
        description: 'Inspect and edit PATH and variables with previews and backups.',
      },
      {
        to: '/history',
        label: 'History',
        icon: History,
        title: 'History',
        description: 'Audit log of installs, uninstalls, verification and environment changes.',
      },
    ],
  },
  {
    label: 'System',
    items: [
      {
        to: '/settings',
        label: 'Settings',
        icon: Settings,
        title: 'Settings',
        description: 'Configure install locations, verification, network and notifications.',
      },
    ],
  },
];

export const ALL_NAV_ITEMS: NavItem[] = NAV_GROUPS.flatMap((group) => group.items);

export function routeMeta(pathname: string): { title: string; description: string } {
  const item =
    ALL_NAV_ITEMS.find((entry) => entry.to === pathname) ??
    ALL_NAV_ITEMS.find((entry) => entry.to !== '/' && pathname.startsWith(entry.to));
  return {
    title: item?.title ?? 'DevForge',
    description: item?.description ?? 'Development environment manager',
  };
}

export function isActiveRoute(pathname: string, to: string): boolean {
  if (to === '/') return pathname === '/';
  return pathname === to || pathname.startsWith(`${to}/`);
}
