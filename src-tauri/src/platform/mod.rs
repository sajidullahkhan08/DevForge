//! Platform abstraction layer.
//!
//! Windows uses the Win32 Registry/Service APIs directly (no PowerShell).
//! macOS and Linux use a managed environment store (`unix_env.json`) merged
//! with process environment, best-effort service checks and no registry.

#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
mod windows;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::error::{AppError, Result};
use crate::types::EnvScope;

/// OS-specific environment, registry and service operations.
pub trait Platform: Send + Sync {
    /// Short platform name (`windows`, `macos`, `linux`).
    fn name(&self) -> &'static str;

    /// Name of the PATH variable as displayed by the OS.
    fn path_var(&self) -> &'static str {
        "PATH"
    }

    fn get_env_var(&self, scope: EnvScope, name: &str) -> Result<Option<String>>;
    fn set_env_var(&self, scope: EnvScope, name: &str, value: &str) -> Result<()>;
    fn remove_env_var(&self, scope: EnvScope, name: &str) -> Result<()>;

    /// Read PATH as a list of entries (empty entries removed).
    fn get_path(&self, scope: EnvScope) -> Result<Vec<String>> {
        let raw = self.get_env_var(scope, "PATH")?.unwrap_or_default();
        Ok(crate::utils::path::split_path_list(&raw))
    }

    /// Write PATH from a list of entries.
    fn set_path(&self, scope: EnvScope, entries: &[String]) -> Result<()> {
        let joined = crate::utils::path::join_path_list(entries);
        self.set_env_var(scope, "PATH", &joined)
    }

    /// Whether a Windows registry key path (e.g. `HKCU\\Software\\...`) exists.
    fn registry_key_exists(&self, key: &str) -> Result<bool>;

    /// Read a string value from a registry key.
    fn registry_read_string(&self, key: &str, value_name: &str) -> Result<Option<String>>;

    /// Whether an OS service with the given name exists.
    fn service_exists(&self, name: &str) -> Result<bool>;

    /// Whether the current process has administrator/root privileges.
    fn is_admin(&self) -> bool;

    /// Human-readable OS version string.
    fn os_version(&self) -> String;
}

/// Get the platform implementation for the current OS.
pub fn current_platform() -> std::sync::Arc<dyn Platform> {
    #[cfg(windows)]
    {
        std::sync::Arc::new(windows::WindowsPlatform::new())
    }
    #[cfg(not(windows))]
    {
        std::sync::Arc::new(unix::UnixPlatform::new())
    }
}

/// A platform implementation backed entirely by in-memory maps (used by tests
/// and as a fallback for environments without OS integration).
#[derive(Debug, Default)]
pub struct InMemoryPlatform {
    values: std::sync::Mutex<std::collections::HashMap<(EnvScope, String), String>>,
    registry: std::sync::Mutex<
        std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    >,
    services: std::sync::Mutex<std::collections::HashSet<String>>,
    admin: bool,
}

impl InMemoryPlatform {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_admin(mut self, admin: bool) -> Self {
        self.admin = admin;
        self
    }

    pub fn add_registry_key(&self, key: &str, value_name: &str, value: &str) {
        if let Ok(mut reg) = self.registry.lock() {
            reg.entry(key.to_string())
                .or_default()
                .insert(value_name.to_string(), value.to_string());
        }
    }

    pub fn add_service(&self, name: &str) {
        if let Ok(mut svc) = self.services.lock() {
            svc.insert(name.to_string());
        }
    }
}

impl Platform for InMemoryPlatform {
    fn name(&self) -> &'static str {
        "memory"
    }

    fn get_env_var(&self, scope: EnvScope, name: &str) -> Result<Option<String>> {
        let map = self
            .values
            .lock()
            .map_err(|_| AppError::Other("memory platform lock poisoned".into()))?;
        Ok(map.get(&(scope, name.to_ascii_uppercase())).cloned())
    }

    fn set_env_var(&self, scope: EnvScope, name: &str, value: &str) -> Result<()> {
        let mut map = self
            .values
            .lock()
            .map_err(|_| AppError::Other("memory platform lock poisoned".into()))?;
        map.insert((scope, name.to_ascii_uppercase()), value.to_string());
        Ok(())
    }

    fn remove_env_var(&self, scope: EnvScope, name: &str) -> Result<()> {
        let mut map = self
            .values
            .lock()
            .map_err(|_| AppError::Other("memory platform lock poisoned".into()))?;
        map.remove(&(scope, name.to_ascii_uppercase()));
        Ok(())
    }

    fn registry_key_exists(&self, key: &str) -> Result<bool> {
        let reg = self
            .registry
            .lock()
            .map_err(|_| AppError::Other("memory platform lock poisoned".into()))?;
        Ok(reg.contains_key(&key.to_ascii_lowercase()) || reg.contains_key(key))
    }

    fn registry_read_string(&self, key: &str, value_name: &str) -> Result<Option<String>> {
        let reg = self
            .registry
            .lock()
            .map_err(|_| AppError::Other("memory platform lock poisoned".into()))?;
        Ok(reg
            .get(key)
            .or_else(|| reg.get(&key.to_ascii_lowercase()))
            .and_then(|values| values.get(value_name))
            .cloned())
    }

    fn service_exists(&self, name: &str) -> Result<bool> {
        let svc = self
            .services
            .lock()
            .map_err(|_| AppError::Other("memory platform lock poisoned".into()))?;
        Ok(svc.contains(name))
    }

    fn is_admin(&self) -> bool {
        self.admin
    }

    fn os_version(&self) -> String {
        "MemoryOS 1.0".to_string()
    }
}

/// Split a command line into program + arguments, respecting single/double
/// quotes and backslash-escaped quotes.
pub fn split_command_line(line: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = line.chars().peekable();
    let mut has_token = false;
    while let Some(ch) = chars.next() {
        match ch {
            '\\' if in_double || (!in_single && chars.peek() == Some(&'"')) => {
                if let Some(next) = chars.next() {
                    current.push(next);
                    has_token = true;
                }
            }
            '\'' if !in_double => {
                in_single = !in_single;
                has_token = true;
            }
            '"' if !in_single => {
                in_double = !in_double;
                has_token = true;
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if has_token {
                    parts.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            c => {
                current.push(c);
                has_token = true;
            }
        }
    }
    if has_token {
        parts.push(current);
    }
    parts
}

/// Output of a finished child process.
#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub combined: String,
    pub duration_ms: u64,
}

/// Build a PATH value merging process PATH, user PATH, system PATH and extra
/// directories (extra directories first). Deduplicated.
pub fn merged_path_string(platform: &dyn Platform, extra_dirs: &[PathBuf]) -> String {
    let mut entries: Vec<String> = Vec::new();
    for dir in extra_dirs {
        let s = dir.to_string_lossy().to_string();
        if !s.trim().is_empty() {
            entries.push(s);
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        entries.extend(crate::utils::path::split_path_list(&path));
    }
    for scope in [EnvScope::User, EnvScope::System] {
        if let Ok(Some(raw)) = platform.get_env_var(scope, "PATH") {
            entries.extend(crate::utils::path::split_path_list(&raw));
        }
    }
    crate::utils::path::join_path_list(&crate::utils::path::dedupe_paths(entries))
}

/// Resolve a program name using a specific PATH value.
pub fn resolve_program(command: &str, path_var: &str) -> Option<PathBuf> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let direct = Path::new(command);
    if direct.components().count() > 1 || direct.is_absolute() {
        return direct.exists().then(|| direct.to_path_buf());
    }
    which::which_in(command, Some(path_var), cwd).ok()
}

/// Run a command (program + args) with a timeout, capturing stdout/stderr.
pub fn run_command(
    program: &str,
    args: &[String],
    timeout: Duration,
    path_var: &str,
) -> Result<CommandOutput> {
    let started = Instant::now();
    let exe = resolve_program(program, path_var)
        .ok_or_else(|| AppError::Platform(format!("command '{program}' was not found on PATH")))?;

    let mut cmd = std::process::Command::new(&exe);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .env("PATH", path_var);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| AppError::Platform(format!("failed to start '{program}': {e}")))?;

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(AppError::Platform(format!(
                        "command '{program}' timed out after {} ms",
                        timeout.as_millis()
                    )));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(AppError::Platform(format!(
                    "failed waiting for '{program}': {e}"
                )));
            }
        }
    };
    let output = child
        .wait_with_output()
        .map_err(|e| AppError::Platform(format!("failed to collect output of '{program}': {e}")))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined = match (stdout.is_empty(), stderr.is_empty()) {
        (false, false) => format!("{stdout}\n{stderr}"),
        (false, true) => stdout.clone(),
        (true, false) => stderr.clone(),
        (true, true) => String::new(),
    };
    Ok(CommandOutput {
        success: status.success(),
        exit_code: status.code(),
        stdout,
        stderr,
        combined,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

/// Run a full command line string (e.g. `rg --version`).
pub fn run_command_line(line: &str, timeout: Duration, path_var: &str) -> Result<CommandOutput> {
    let parts = split_command_line(line);
    let Some((program, args)) = parts.split_first() else {
        return Err(AppError::Validation("empty command".into()));
    };
    run_command(program, args, timeout, path_var)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_quoted_command_lines() {
        assert_eq!(split_command_line("rg --version"), vec!["rg", "--version"]);
        assert_eq!(
            split_command_line("cmd /C \"echo hello world\""),
            vec!["cmd", "/C", "echo hello world"]
        );
        assert_eq!(split_command_line("  "), Vec::<String>::new());
        assert_eq!(split_command_line("a 'b c' d"), vec!["a", "b c", "d"]);
    }

    #[test]
    fn in_memory_platform_env_crud() {
        let p = InMemoryPlatform::new();
        assert_eq!(p.get_env_var(EnvScope::User, "FOO").unwrap(), None);
        p.set_env_var(EnvScope::User, "FOO", "bar").unwrap();
        assert_eq!(
            p.get_env_var(EnvScope::User, "foo").unwrap().as_deref(),
            Some("bar")
        );
        assert_eq!(p.get_env_var(EnvScope::System, "FOO").unwrap(), None);
        p.remove_env_var(EnvScope::User, "FOO").unwrap();
        assert_eq!(p.get_env_var(EnvScope::User, "FOO").unwrap(), None);

        let entries = vec!["/opt/devforge/a".to_string(), "/opt/devforge/b".to_string()];
        p.set_path(EnvScope::User, &entries).unwrap();
        assert_eq!(p.get_path(EnvScope::User).unwrap(), entries);
    }

    #[test]
    fn in_memory_platform_registry_and_services() {
        let p = InMemoryPlatform::new();
        assert!(!p.registry_key_exists("HKCU\\Software\\Demo").unwrap());
        p.add_registry_key("HKCU\\Software\\Demo", "DisplayVersion", "1.2.3");
        assert!(p.registry_key_exists("HKCU\\Software\\Demo").unwrap());
        assert_eq!(
            p.registry_read_string("HKCU\\Software\\Demo", "DisplayVersion")
                .unwrap()
                .as_deref(),
            Some("1.2.3")
        );
        assert_eq!(
            p.registry_read_string("HKCU\\Software\\Demo", "Nope")
                .unwrap(),
            None
        );
        assert!(!p.service_exists("svc").unwrap());
        p.add_service("svc");
        assert!(p.service_exists("svc").unwrap());
    }

    #[test]
    fn merged_path_prepends_extra_dirs() {
        let p = InMemoryPlatform::new();
        p.set_env_var(EnvScope::User, "PATH", "/opt/devforge/userbin")
            .unwrap();
        let merged = merged_path_string(&p, &[PathBuf::from("/opt/devforge/extra")]);
        let entries = crate::utils::path::split_path_list(&merged);
        assert_eq!(entries[0], "/opt/devforge/extra");
        assert!(entries.iter().any(|e| e == "/opt/devforge/userbin"));
    }

    #[cfg(windows)]
    #[test]
    fn runs_cmd_and_captures_output() {
        let p = InMemoryPlatform::new();
        let path = merged_path_string(&p, &[]);
        let out =
            run_command_line("cmd /C echo hello-devforge", Duration::from_secs(10), &path).unwrap();
        assert!(out.success);
        assert!(out.stdout.contains("hello-devforge"));
        assert!(out.combined.contains("hello-devforge"));
        let out = run_command_line("cmd /C exit 3", Duration::from_secs(10), &path).unwrap();
        assert!(!out.success);
        assert_eq!(out.exit_code, Some(3));
    }

    #[cfg(windows)]
    #[test]
    fn missing_command_is_an_error() {
        let p = InMemoryPlatform::new();
        let path = merged_path_string(&p, &[]);
        let err = run_command_line(
            "definitely-not-a-real-tool-xyz --version",
            Duration::from_secs(5),
            &path,
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Platform(_)));
    }
}
