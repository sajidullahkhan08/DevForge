import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';

interface AppInfo {
  name: string;
  version: string;
  os: string;
  arch: string;
}

export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);

  useEffect(() => {
    invoke<AppInfo>('app_info').then(setInfo).catch(console.error);
  }, []);

  return (
    <main className="flex h-full items-center justify-center">
      <div className="rounded-xl border border-white/10 bg-white/5 px-8 py-6 text-center">
        <h1 className="text-2xl font-semibold">DevForge</h1>
        <p className="mt-2 text-sm text-slate-400">
          {info ? `${info.name} v${info.version} · ${info.os}/${info.arch}` : 'Connecting to backend…'}
        </p>
      </div>
    </main>
  );
}
