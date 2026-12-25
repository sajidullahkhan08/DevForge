// Regenerates src-tauri/catalogue/archive.json from upstream release metadata.
// Usage: node scripts/update-archive-catalogue.mjs
import { writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const OUT = path.resolve(__dirname, '../src-tauri/catalogue/archive.json');
// The GitHub REST API is rate limited to 60 requests/hour unauthenticated, so
// release metadata is scraped from the public release pages instead. GitHub
// renders the full asset list (names, sizes and sha256 digests) in the
// `/releases/expanded_assets/<tag>` fragment, and the direct download URLs
// (`github.com/.../releases/download/...`) do not hit the API rate limit.

const UA = { 'User-Agent': 'Mozilla/5.0 (compatible; devforge-catalogue-updater)' };

const selectors = {
  winX64: /x86_64-pc-windows-msvc\.zip$|[-_]windows-x64\.zip$|[-_]win-x64\.zip$/,
  linuxX64: /x86_64-unknown-linux-(musl|gnu)\.tar\.gz$|x86_64-unknown-linux-gnu\.zip$|linux-x64\.zip$|linux-amd64\.zip$|linux-x64\.tar\.gz$/,
  macX64: /x86_64-apple-darwin\.(tar\.gz|zip)$|darwin-x64\.(zip|tar\.gz)$/,
  macArm64: /aarch64-apple-darwin\.(tar\.gz|zip)$|darwin-aarch64\.zip$|darwin-arm64\.(zip|tar\.gz)$/,
};

function pick(assets, regex, prefer) {
  const matches = assets.filter((a) => regex.test(a.name));
  if (prefer) {
    const preferred = matches.find((a) => prefer.test(a.name));
    if (preferred) return preferred;
  }
  return matches[0];
}

function assetFor(os, arch, asset) {
  if (!asset) return null;
  const raw = asset.digest || (asset.sha256 ? `sha256:${asset.sha256}` : null);
  const checksum = raw ? (raw.startsWith('sha256:') ? raw : `sha256:${raw}`) : null;
  return {
    os,
    arch,
    url: asset.url,
    checksum,
    sizeBytes: asset.size ?? asset.sizeBytes ?? null,
  };
}

function escapeRegExp(s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

async function fetchGithub(repo) {
  // 1. Resolve the latest tag from the redirect of /releases/latest.
  const latest = await fetch(`https://github.com/${repo}/releases/latest`, {
    headers: UA,
    redirect: 'manual',
  });
  const location = latest.headers.get('location') || '';
  const tagMatch = location.match(/\/releases\/tag\/([^/?#]+)$/);
  if (!tagMatch) throw new Error(`GitHub ${repo}: could not resolve latest tag (${latest.status})`);
  const tag = decodeURIComponent(tagMatch[1]);

  // 2. Scrape the expanded assets fragment (paginated, 10 per page).
  const assets = new Map();
  for (let page = 1; page <= 20; page += 1) {
    const url = `https://github.com/${repo}/releases/expanded_assets/${encodeURIComponent(tag)}?page=${page}`;
    const res = await fetch(url, { headers: UA });
    if (!res.ok) throw new Error(`GitHub ${repo}: expanded_assets HTTP ${res.status}`);
    const html = await res.text();

    const digestByFile = new Map();
    for (const m of html.matchAll(/aria-label="Copy to clipboard digest for ([^"]+)"[^>]*?value="(sha256:[0-9a-f]{64})"/g)) {
      digestByFile.set(m[1], m[2]);
    }

    let added = 0;
    const hrefRe = new RegExp(`href="/${escapeRegExp(repo)}/releases/download/[^/"]+/([^"]+)"`, 'g');
    for (const m of html.matchAll(hrefRe)) {
      const filename = decodeURIComponent(m[1]);
      if (assets.has(filename)) continue;
      assets.set(filename, {
        name: filename,
        url: `https://github.com/${repo}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(filename)}`,
        digest: digestByFile.get(filename) || null,
        size: null,
      });
      added += 1;
    }
    if (added === 0) break;
  }
  if (assets.size === 0) throw new Error(`GitHub ${repo}: no assets found for ${tag}`);
  return { tag, assets: [...assets.values()] };
}

const ghPackages = [
  {
    id: 'ripgrep', name: 'ripgrep', repo: 'BurntSushi/ripgrep', category: 'developerTool',
    description: 'Fast line-oriented recursive search tool (rg) that respects .gitignore.',
    homepage: 'https://github.com/BurntSushi/ripgrep', license: 'MIT OR Unlicense', icon: 'search',
    tags: ['search', 'grep', 'cli'], aliases: ['rg'],
    pathEntries: ['{install_dir}'],
    verify: [{ command: 'rg', args: ['--version'], expectedOutput: 'ripgrep' }],
    detect: ['rg --version'],
  },
  {
    id: 'fd', name: 'fd', repo: 'sharkdp/fd', category: 'developerTool',
    description: 'Simple, fast and user-friendly alternative to find.',
    homepage: 'https://github.com/sharkdp/fd', license: 'MIT OR Apache-2.0', icon: 'folder-search',
    tags: ['find', 'search', 'cli'], aliases: ['find'],
    pathEntries: ['{install_dir}'],
    verify: [{ command: 'fd', args: ['--version'], expectedOutput: 'fd' }],
    detect: ['fd --version'],
  },
  {
    id: 'bat', name: 'bat', repo: 'sharkdp/bat', category: 'developerTool',
    description: 'Cat clone with syntax highlighting and Git integration.',
    homepage: 'https://github.com/sharkdp/bat', license: 'MIT OR Apache-2.0', icon: 'file-text',
    tags: ['cat', 'syntax', 'cli'], aliases: ['cat'],
    pathEntries: ['{install_dir}'],
    verify: [{ command: 'bat', args: ['--version'], expectedOutput: 'bat' }],
    detect: ['bat --version'],
  },
  {
    id: 'starship', name: 'Starship', repo: 'starship/starship', category: 'utility',
    description: 'Minimal, fast and customizable cross-shell prompt.',
    homepage: 'https://starship.rs', license: 'ISC', icon: 'rocket',
    tags: ['prompt', 'shell', 'cli'], aliases: ['starship prompt'],
    pathEntries: ['{install_dir}'],
    verify: [{ command: 'starship', args: ['--version'], expectedOutput: 'starship' }],
    detect: ['starship --version'],
  },
  {
    id: 'deno', name: 'Deno', repo: 'denoland/deno', category: 'runtime',
    description: 'Secure JavaScript and TypeScript runtime with built-in tooling.',
    homepage: 'https://deno.com', license: 'MIT', icon: 'shield',
    tags: ['javascript', 'typescript', 'runtime'], aliases: ['deno js'],
    pathEntries: ['{install_dir}'],
    verify: [{ command: 'deno', args: ['--version'], expectedOutput: 'deno' }],
    detect: ['deno --version'],
  },
  {
    id: 'bun', name: 'Bun', repo: 'oven-sh/bun', category: 'runtime',
    description: 'Fast all-in-one JavaScript runtime, bundler, test runner and package manager.',
    homepage: 'https://bun.sh', license: 'MIT', icon: 'zap',
    tags: ['javascript', 'typescript', 'runtime', 'package-manager'], aliases: ['bun js'],
    pathEntries: ['{install_dir}'],
    verify: [{ command: 'bun', args: ['--version'] }],
    detect: ['bun --version'],
  },
  {
    id: 'uv', name: 'uv', repo: 'astral-sh/uv', category: 'developerTool',
    description: 'Extremely fast Python package and project manager written in Rust.',
    homepage: 'https://docs.astral.sh/uv', license: 'MIT OR Apache-2.0', icon: 'package',
    tags: ['python', 'package-manager', 'pip'], aliases: ['uv python'],
    pathEntries: ['{install_dir}'],
    verify: [{ command: 'uv', args: ['--version'], expectedOutput: 'uv' }],
    detect: ['uv --version'],
  },
  {
    id: 'ruff', name: 'Ruff', repo: 'astral-sh/ruff', category: 'developerTool',
    description: 'Extremely fast Python linter and code formatter.',
    homepage: 'https://docs.astral.sh/ruff', license: 'MIT', icon: 'check-check',
    tags: ['python', 'linter', 'formatter'], aliases: ['ruff python lint'],
    pathEntries: ['{install_dir}'],
    verify: [{ command: 'ruff', args: ['--version'], expectedOutput: 'ruff' }],
    detect: ['ruff --version'],
  },
];

async function buildGithubPkg(cfg) {
  const { tag, assets } = await fetchGithub(cfg.repo);
  const version = tag.replace(/^(bun-)?v/, '');
  const picked = [
    assetFor('windows', 'x64', pick(assets, selectors.winX64)),
    assetFor('linux', 'x64', pick(assets, selectors.linuxX64, /musl/)),
    assetFor('macos', 'x64', pick(assets, selectors.macX64)),
    assetFor('macos', 'arm64', pick(assets, selectors.macArm64)),
  ].filter(Boolean);
  if (!picked.length) throw new Error(`No assets selected for ${cfg.id}`);
  for (const a of picked) {
    if (!a.checksum) throw new Error(`Missing digest for ${cfg.id}: ${a.url}`);
  }
  const { repo, pathEntries, verify, detect, ...rest } = cfg;
  return {
    ...rest,
    installationMethod: 'archive',
    versions: [{ version, isDefault: true, assets: picked }],
    environment: { pathEntries, variables: [] },
    verification: {
      commands: verify.map((v) => ({ ...v, timeoutMs: 10000 })),
      files: [],
      registryKeys: [],
      services: [],
    },
    detection: { commands: detect, paths: [], registryKeys: [], services: [] },
  };
}

async function buildZig() {
  const index = await (await fetch('https://ziglang.org/download/index.json', { headers: UA })).json();
  const version = Object.keys(index).find((k) => /^\d+\.\d+\.\d+$/.test(k));
  const entry = index[version];
  const win = entry['x86_64-windows'];
  return {
    id: 'zig', name: 'Zig', category: 'compiler',
    description: 'General-purpose programming language and toolchain for maintaining robust, optimal and reusable software.',
    homepage: 'https://ziglang.org', license: 'MIT', icon: 'hammer',
    tags: ['compiler', 'c', 'c++', 'zig', 'toolchain'], aliases: ['zig cc'],
    installationMethod: 'archive',
    platforms: ['windows'],
    versions: [{
      version, isDefault: true,
      assets: [{
        os: 'windows', arch: 'x64', url: win.tarball,
        checksum: `sha256:${win.shasum}`, sizeBytes: win.size != null ? Number(win.size) : null,
      }],
    }],
    environment: { pathEntries: ['{install_dir}'], variables: [] },
    verification: { commands: [{ command: 'zig', args: ['version'], timeoutMs: 10000 }], files: [], registryKeys: [], services: [] },
    detection: { commands: ['zig version'], paths: [], registryKeys: [], services: [] },
  };
}

async function buildGo() {
  const releases = await (await fetch('https://go.dev/dl/?mode=json', { headers: UA })).json();
  const rel = releases[0];
  const version = rel.version.replace(/^go/, '');
  const wanted = [
    ['windows', 'x64', 'windows', 'amd64'],
    ['linux', 'x64', 'linux', 'amd64'],
    ['macos', 'arm64', 'darwin', 'arm64'],
    ['macos', 'x64', 'darwin', 'amd64'],
  ];
  const assets = [];
  for (const [os, arch, gos, goarch] of wanted) {
    const f = rel.files.find((file) => file.os === gos && file.arch === goarch && file.kind === 'archive');
    if (f) {
      assets.push({
        os, arch,
        url: `https://go.dev/dl/${f.filename}`,
        checksum: `sha256:${f.sha256}`,
        sizeBytes: f.size,
      });
    }
  }
  return {
    id: 'go', name: 'Go', category: 'language',
    description: 'Go programming language toolchain (compiler, standard library and tooling).',
    homepage: 'https://go.dev', license: 'BSD-3-Clause', icon: 'hexagon',
    tags: ['language', 'golang', 'compiler'], aliases: ['golang'],
    installationMethod: 'archive',
    versions: [{ version, isDefault: true, assets }],
    environment: { pathEntries: ['{install_dir}/bin'], variables: [], unixPathEntries: null },
    verification: {
      commands: [{ command: 'go', args: ['version'], expectedOutput: 'go version', timeoutMs: 15000 }],
      files: [], registryKeys: [], services: [],
    },
    detection: { commands: ['go version'], paths: [], registryKeys: [], services: [] },
  };
}

async function buildNode() {
  const index = await (await fetch('https://nodejs.org/dist/index.json', { headers: UA })).json();
  const lts = index.find((r) => r.lts);
  const version = lts.version.replace(/^v/, '');
  const shasums = await (await fetch(`https://nodejs.org/dist/v${version}/SHASUMS256.txt`, { headers: UA })).text();
  const sums = new Map(
    shasums.split('\n').filter(Boolean).map((line) => {
      const [hash, file] = line.trim().split(/\s+/);
      return [file, hash];
    }),
  );
  const files = [
    ['windows', 'x64', `node-v${version}-win-x64.zip`],
    ['linux', 'x64', `node-v${version}-linux-x64.tar.gz`],
    ['macos', 'x64', `node-v${version}-darwin-x64.tar.gz`],
    ['macos', 'arm64', `node-v${version}-darwin-arm64.tar.gz`],
  ];
  const assets = files.map(([os, arch, filename]) => ({
    os, arch,
    url: `https://nodejs.org/dist/v${version}/${filename}`,
    checksum: `sha256:${sums.get(filename)}`,
    sizeBytes: null,
  }));
  for (const a of assets) if (a.checksum === 'sha256:undefined') throw new Error(`Missing node shasum for ${a.url}`);
  return {
    id: 'nodejs', name: 'Node.js', category: 'runtime',
    description: 'JavaScript runtime built on V8, bundled with npm. LTS release.',
    homepage: 'https://nodejs.org', license: 'MIT', icon: 'hexagon',
    tags: ['javascript', 'runtime', 'npm', 'node'], aliases: ['node', 'npm'],
    installationMethod: 'archive',
    versions: [{ version, isDefault: true, assets }],
    environment: { pathEntries: ['{install_dir}'], variables: [], unixPathEntries: ['{install_dir}/bin'] },
    verification: {
      commands: [
        { command: 'node', args: ['--version'], timeoutMs: 10000 },
        { command: 'npm', args: ['--version'], timeoutMs: 15000 },
      ],
      files: [], registryKeys: [], services: [],
    },
    detection: { commands: ['node --version'], paths: [], registryKeys: [], services: [] },
  };
}

const packages = [];
for (const cfg of ghPackages) {
  packages.push(await buildGithubPkg(cfg));
  console.log(`ok ${cfg.id}`);
}
packages.push(await buildZig());
console.log('ok zig');
packages.push(await buildGo());
console.log('ok go');
packages.push(await buildNode());
console.log('ok nodejs');

await writeFile(OUT, JSON.stringify({ packages }, null, 2) + '\n', 'utf8');
console.log(`wrote ${OUT} (${packages.length} packages)`);
