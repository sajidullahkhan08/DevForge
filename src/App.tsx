import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { HashRouter, Navigate, Route, Routes } from 'react-router-dom';

import { ErrorBoundary } from '@/components/ErrorBoundary';
import { MainLayout } from '@/components/layout/MainLayout';
import { DashboardPage } from '@/pages/DashboardPage';
import { DiscoverPage } from '@/pages/DiscoverPage';
import { EnvironmentPage } from '@/pages/EnvironmentPage';
import { HistoryPage } from '@/pages/HistoryPage';
import { InstalledPage } from '@/pages/InstalledPage';
import { ProfilesPage } from '@/pages/ProfilesPage';
import { ProjectsPage } from '@/pages/ProjectsPage';
import { QueuePage } from '@/pages/QueuePage';
import { SettingsPage } from '@/pages/SettingsPage';

export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: {
        retry: 1,
        refetchOnWindowFocus: false,
        staleTime: 5_000,
      },
      mutations: {
        retry: 0,
      },
    },
  });
}

export default function App({ queryClient }: { queryClient?: QueryClient }) {
  const client = queryClient ?? createQueryClient();
  return (
    <ErrorBoundary>
      <QueryClientProvider client={client}>
        <HashRouter>
          <Routes>
            <Route element={<MainLayout />}>
              <Route path="/" element={<DashboardPage />} />
              <Route path="/discover" element={<DiscoverPage />} />
              <Route path="/installed" element={<InstalledPage />} />
              <Route path="/profiles" element={<ProfilesPage />} />
              <Route path="/projects" element={<ProjectsPage />} />
              <Route path="/queue" element={<QueuePage />} />
              <Route path="/environment" element={<EnvironmentPage />} />
              <Route path="/history" element={<HistoryPage />} />
              <Route path="/settings" element={<SettingsPage />} />
              <Route path="*" element={<Navigate to="/" replace />} />
            </Route>
          </Routes>
        </HashRouter>
      </QueryClientProvider>
    </ErrorBoundary>
  );
}
