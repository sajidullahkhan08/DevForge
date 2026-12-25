import { FolderGit2, GitBranch, Rocket, ScrollText, ShieldCheck } from 'lucide-react';

import { Badge } from '@/components/ui/Badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/Card';

const FEATURES = [
  {
    icon: GitBranch,
    title: 'Pin versions per project',
    description:
      'Record the exact tool versions a repository expects so every checkout can be brought to a known-good state.',
  },
  {
    icon: ScrollText,
    title: 'Generate activation scripts',
    description:
      'Create .devforge/activate.ps1 and .devforge/activate.sh that prepend the pinned tools to PATH for the current shell.',
  },
  {
    icon: ShieldCheck,
    title: 'Respect the managed install root',
    description:
      'Activation scripts point at versioned install directories managed by DevForge — no global changes required.',
  },
];

export function ProjectsPage() {
  return (
    <div className="space-y-5">
      <Card>
        <CardHeader>
          <div className="flex items-start gap-3">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-accent-soft text-accent">
              <FolderGit2 className="size-5" aria-hidden="true" />
            </div>
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <CardTitle className="text-base">Projects & version pinning</CardTitle>
                <Badge tone="accent">
                  <Rocket className="size-3" aria-hidden="true" />
                  Coming next
                </Badge>
              </div>
              <CardDescription className="mt-1 text-xs">
                Project-level toolchains are being built. The groundwork — versioned install
                directories, the detection service and the registry — is already in place.
              </CardDescription>
            </div>
          </div>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="grid gap-3 md:grid-cols-3">
            {FEATURES.map((feature) => (
              <div key={feature.title} className="rounded-lg border border-border bg-surface-2/40 p-4">
                <feature.icon className="size-4 text-accent" aria-hidden="true" />
                <p className="mt-2 text-xs font-semibold text-fg">{feature.title}</p>
                <p className="mt-1 text-[11px] leading-relaxed text-muted">{feature.description}</p>
              </div>
            ))}
          </div>
          <p className="text-[11px] leading-relaxed text-muted">
            In the meantime you can install packages globally from Discover or Profiles and use the
            Installed page to verify, update or remove them. Installed tools are registered on PATH
            according to your Settings.
          </p>
        </CardContent>
      </Card>
    </div>
  );
}
