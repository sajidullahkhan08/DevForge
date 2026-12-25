# 14. Glossary

## A

**Activation Script**: A script (PowerShell on Windows, Bash on Unix) generated per-project to set up the correct tool versions.

**AppContext**: The central context object injected into all services, providing access to database, config, logger, HTTP client, and platform.

**Architecture**: The overall structure and design of the system.

## C

**Canonical Identity**: A unique identifier for a software package across different sources (e.g., "python" maps to Python from any source).

**Catalogue**: The merged view of all available packages from all sources.

**Checksum**: SHA-256 hash used to verify download integrity.

**Cycle Detection**: Algorithm to detect circular dependencies in package dependency graphs.

## D

**Detection**: The process of identifying installed software using multiple methods (registry, commands, files, services).

**Discovery**: The process of searching, ranking, and deduplicating packages from multiple sources.

## E

**Environment Variable**: A named value that affects process behavior (e.g., PATH, JAVA_HOME).

**EnvScope**: The scope of an environment variable (User or System).

## I

**Installation Method**: How a package is installed (WinGet, Archive, OfficialInstaller, ProjectRecipe).

**Installation Plan**: A generated plan showing all steps, dependencies, and estimated resources before installation.

**IPC**: Inter-Process Communication (eliminated in Rust version via single-process design).

## M

**Match Tier**: The quality of a search match (Exact, Alias, Fuzzy, Partial).

## P

**Package Definition**: A curated definition of a software package including versions, dependencies, detection, and verification specs.

**Platform**: Operating system abstraction (Windows, macOS, Linux).

**Plan Step**: A single step in an installation plan (install one package).

**Profile**: A predefined set of packages for a specific development environment (e.g., Python Development).

## Q

**Queue**: Serialized installation queue with progress tracking.

## R

**Registry**: The curated collection of package definitions.

**Registry Version**: A specific version of a package with download URL, checksum, and size.

## S

**Service**: A modular component providing specific functionality (Discovery, Install, Detection, etc.).

**Service Trait**: Rust trait defining the interface for a service.

**Source Provenance**: Tracking which source provided a package or version (Catalogue, WinGet, VendorFeed).

## T

**Tauri**: The application framework used (Rust backend + WebView frontend).

**Topological Sort**: Algorithm to order packages by dependencies (dependencies first).

**Trait**: Rust language feature for defining shared behavior (like interfaces).

## V

**Verification**: The process of confirming an installation is working correctly using multiple checks.

**Verification Check**: A single check (command, file, registry, service) in a verification run.

**Verification Outcome**: The result of verification (Verified, Partial, Failed, Unknown).

**Version Resolution**: The process of finding available versions from multiple sources and selecting the best one.