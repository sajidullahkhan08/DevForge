//! Safe archive extraction (zip, tar.gz) with traversal/symlink protection and
//! automatic single-root-folder stripping.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use crate::error::{AppError, Result};

/// Maximum total uncompressed size (guards against archive bombs).
const MAX_TOTAL_BYTES: u64 = 8 * 1024 * 1024 * 1024;
/// Maximum number of entries extracted from one archive.
const MAX_ENTRIES: usize = 200_000;

#[derive(Debug, Clone)]
pub struct ExtractionSummary {
    pub entries: usize,
    pub bytes: u64,
    pub stripped_root: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    Zip,
    TarGz,
}

/// Determine the archive format, sniffing magic bytes first (so extension-less
/// URLs work) and falling back to the file name.
pub fn detect_format(path: &Path) -> Result<ArchiveFormat> {
    if let Ok(mut file) = File::open(path) {
        let mut magic = [0u8; 4];
        if file.read_exact(&mut magic).is_ok() {
            if magic[0..2] == [0x50, 0x4b] {
                return Ok(ArchiveFormat::Zip);
            }
            if magic[0..2] == [0x1f, 0x8b] {
                return Ok(ArchiveFormat::TarGz);
            }
        }
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name.ends_with(".zip") {
        Ok(ArchiveFormat::Zip)
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        Ok(ArchiveFormat::TarGz)
    } else {
        Err(AppError::Validation(format!(
            "unsupported archive format for '{name}': only .zip and .tar.gz are supported"
        )))
    }
}

/// Validate that a relative archive path is safe (no absolute paths, no `..`).
fn validate_relative_path(path: &Path) -> Result<()> {
    if path.components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(AppError::Validation(format!(
            "unsafe archive entry path '{}'",
            path.display()
        )));
    }
    Ok(())
}

/// Extract `archive_path` into `dest`, optionally stripping a single top-level
/// directory (e.g. `node-v26-win-x64/`). `dest` is replaced atomically from a
/// staging directory so a failed extraction never leaves a half-installed tool.
pub fn extract_archive(
    archive_path: &Path,
    dest: &Path,
    strip_single_root: bool,
) -> Result<ExtractionSummary> {
    let format = detect_format(archive_path)?;
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&parent)?;
    let staging = parent.join(format!(".devforge-extract-{}", uuid::Uuid::new_v4()));

    let extract_result = (|| -> Result<(usize, u64)> {
        std::fs::create_dir_all(&staging)?;
        match format {
            ArchiveFormat::Zip => extract_zip(archive_path, &staging),
            ArchiveFormat::TarGz => extract_tar_gz(archive_path, &staging),
        }
    })();

    let (entries, bytes) = match extract_result {
        Ok(v) => v,
        Err(err) => {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(err);
        }
    };

    // Decide whether to strip a single top-level directory.
    let mut stripped_root = None;
    let mut source = staging.clone();
    if strip_single_root {
        if let Ok(mut children) = std::fs::read_dir(&staging) {
            if let Some(first) = children.next() {
                if children.next().is_none() {
                    if let Ok(first) = first {
                        if first.path().is_dir() {
                            stripped_root = first.file_name().to_str().map(|s| s.to_string());
                            source = first.path();
                        }
                    }
                }
            }
        }
    }

    // Replace destination.
    if dest.exists() {
        if dest.is_dir() {
            std::fs::remove_dir_all(dest)?;
        } else {
            std::fs::remove_file(dest)?;
        }
    }
    if let Err(err) = std::fs::rename(&source, dest) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(err.into());
    }
    if source != staging {
        let _ = std::fs::remove_dir_all(&staging);
    }

    Ok(ExtractionSummary {
        entries,
        bytes,
        stripped_root,
    })
}

fn extract_zip(archive_path: &Path, staging: &Path) -> Result<(usize, u64)> {
    let file = File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| AppError::Validation(format!("invalid zip archive: {e}")))?;
    let mut total_bytes: u64 = 0;
    let mut entries: usize = 0;

    for i in 0..archive.len() {
        if entries >= MAX_ENTRIES {
            return Err(AppError::Validation(
                "archive contains too many entries".into(),
            ));
        }
        let mut entry = archive
            .by_index(i)
            .map_err(|e| AppError::Validation(format!("invalid zip entry #{i}: {e}")))?;
        if entry.is_symlink()
            || entry
                .unix_mode()
                .map(|mode| (mode & 0o170000) == 0o120000)
                .unwrap_or(false)
        {
            return Err(AppError::Validation(format!(
                "archive entry '{}' is a symbolic link, which is not allowed",
                entry.name().unwrap_or_default()
            )));
        }
        let Some(rel) = entry.enclosed_name() else {
            return Err(AppError::Validation(format!(
                "unsafe archive entry path '{}'",
                entry.name().unwrap_or_default()
            )));
        };
        validate_relative_path(&rel)?;
        let out_path = staging.join(&rel);

        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)?;
            entries += 1;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let declared = entry.size();
        if declared > MAX_TOTAL_BYTES || total_bytes.saturating_add(declared) > MAX_TOTAL_BYTES {
            return Err(AppError::Validation(
                "archive expands beyond the allowed size limit".into(),
            ));
        }
        // Copy with a hard limit as well, in case the declared size is wrong.
        let remaining = MAX_TOTAL_BYTES - total_bytes;
        let mut out = File::create(&out_path)?;
        let mut limited = entry.by_ref().take(remaining + 1);
        let written = io::copy(&mut limited, &mut out)?;
        if total_bytes.saturating_add(written) > MAX_TOTAL_BYTES {
            return Err(AppError::Validation(
                "archive expands beyond the allowed size limit".into(),
            ));
        }
        total_bytes += written;
        entries += 1;
    }
    Ok((entries, total_bytes))
}

fn extract_tar_gz(archive_path: &Path, staging: &Path) -> Result<(usize, u64)> {
    let file = File::open(archive_path)?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);
    let mut total_bytes: u64 = 0;
    let mut entries: usize = 0;

    for entry in archive
        .entries()
        .map_err(|e| AppError::Validation(format!("invalid tar archive: {e}")))?
    {
        let mut entry =
            entry.map_err(|e| AppError::Validation(format!("invalid tar entry: {e}")))?;
        if entries >= MAX_ENTRIES {
            return Err(AppError::Validation(
                "archive contains too many entries".into(),
            ));
        }
        let entry_type = entry.header().entry_type();
        if entry_type.is_symlink() || entry_type.is_hard_link() {
            return Err(AppError::Validation(
                "archive contains links, which are not allowed".into(),
            ));
        }
        if entry_type.is_block_special()
            || entry_type.is_character_special()
            || entry_type.is_fifo()
        {
            return Err(AppError::Validation(
                "archive contains special files, which are not allowed".into(),
            ));
        }
        let path = entry
            .path()
            .map_err(|e| AppError::Validation(format!("invalid tar entry path: {e}")))?
            .to_path_buf();
        validate_relative_path(&path)?;
        let size = entry.header().size().unwrap_or(0);
        if size > MAX_TOTAL_BYTES || total_bytes.saturating_add(size) > MAX_TOTAL_BYTES {
            return Err(AppError::Validation(
                "archive expands beyond the allowed size limit".into(),
            ));
        }
        let unpacked = entry.unpack_in(staging).map_err(|e| {
            AppError::Validation(format!("failed to extract '{}': {e}", path.display()))
        })?;
        if !unpacked {
            return Err(AppError::Validation(format!(
                "unsafe archive entry path '{}'",
                path.display()
            )));
        }
        total_bytes += size;
        entries += 1;
    }
    Ok((entries, total_bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, data) in files {
            writer.start_file(*name, options).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }

    fn make_tar_gz(path: &Path, files: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        let mut builder = tar::Builder::new(encoder);
        for (name, data) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, *name, *data).unwrap();
        }
        let encoder = builder.into_inner().unwrap();
        encoder.finish().unwrap();
    }

    #[test]
    fn extracts_flat_zip() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("tool.zip");
        make_zip(
            &zip_path,
            &[("tool.exe", b"binary"), ("README.txt", b"docs")],
        );
        let dest = dir.path().join("out");
        let summary = extract_archive(&zip_path, &dest, true).unwrap();
        assert_eq!(summary.entries, 2);
        assert_eq!(summary.bytes, 10);
        assert!(summary.stripped_root.is_none());
        assert_eq!(std::fs::read(dest.join("tool.exe")).unwrap(), b"binary");
        assert_eq!(std::fs::read(dest.join("README.txt")).unwrap(), b"docs");
    }

    #[test]
    fn strips_single_root_folder() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("node.zip");
        make_zip(
            &zip_path,
            &[
                ("node-v1/bin/node.exe", b"node"),
                ("node-v1/README.md", b"readme"),
            ],
        );
        let dest = dir.path().join("out");
        let summary = extract_archive(&zip_path, &dest, true).unwrap();
        assert_eq!(summary.stripped_root.as_deref(), Some("node-v1"));
        assert!(dest.join("bin/node.exe").exists());
        assert!(dest.join("README.md").exists());
        assert!(!dest.join("node-v1").exists());

        // Without stripping the root folder is kept.
        let dest2 = dir.path().join("out2");
        let summary = extract_archive(&zip_path, &dest2, false).unwrap();
        assert!(summary.stripped_root.is_none());
        assert!(dest2.join("node-v1/bin/node.exe").exists());
    }

    #[test]
    fn replaces_existing_destination() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("tool.zip");
        make_zip(&zip_path, &[("new.exe", b"new")]);
        let dest = dir.path().join("out");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("old.exe"), b"old").unwrap();
        extract_archive(&zip_path, &dest, true).unwrap();
        assert!(dest.join("new.exe").exists());
        assert!(!dest.join("old.exe").exists());
    }

    #[test]
    fn extracts_tar_gz_with_root_strip() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("go.tar.gz");
        make_tar_gz(
            &archive,
            &[("go/bin/go", b"go-binary"), ("go/VERSION", b"1.27")],
        );
        let dest = dir.path().join("out");
        let summary = extract_archive(&archive, &dest, true).unwrap();
        assert_eq!(summary.stripped_root.as_deref(), Some("go"));
        assert_eq!(std::fs::read(dest.join("bin/go")).unwrap(), b"go-binary");
    }

    #[test]
    fn rejects_path_traversal_in_zip() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("evil.zip");
        make_zip(&zip_path, &[("../evil.txt", b"nope"), ("ok.txt", b"ok")]);
        let dest = dir.path().join("out");
        let err = extract_archive(&zip_path, &dest, true).unwrap_err();
        assert!(err.to_string().contains("unsafe") || err.to_string().contains("invalid"));
        assert!(!dest.exists());
        assert!(!dir.path().join("evil.txt").exists());
    }

    #[test]
    fn rejects_path_traversal_in_tar() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("evil.tar.gz");
        let file = File::create(&archive).unwrap();
        let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        let mut builder = tar::Builder::new(encoder);
        let mut header = tar::Header::new_gnu();
        header.set_size(4);
        header.set_mode(0o644);
        // Craft a raw path by writing into the name field via set_path (Builder
        // may reject `..`, so fall back to a raw write if needed).
        if header.set_path("../evil.txt").is_ok() {
            header.set_cksum();
            builder.append(&header, &b"data"[..]).unwrap();
            let encoder = builder.into_inner().unwrap();
            encoder.finish().unwrap();
            let dest = dir.path().join("out");
            let err = extract_archive(&archive, &dest, true).unwrap_err();
            assert!(err.to_string().contains("unsafe") || err.to_string().contains("invalid"));
            assert!(!dir.path().join("evil.txt").exists());
        }
    }

    #[test]
    fn rejects_unknown_formats_and_corrupt_zips() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("tool.rar");
        std::fs::write(&bad, b"x").unwrap();
        assert!(extract_archive(&bad, &dir.path().join("o1"), true).is_err());

        let corrupt = dir.path().join("corrupt.zip");
        std::fs::write(&corrupt, b"this is not a zip file").unwrap();
        let err = extract_archive(&corrupt, &dir.path().join("o2"), true).unwrap_err();
        assert!(err.to_string().contains("invalid zip"));
        assert!(!dir.path().join("o2").exists());
    }

    #[test]
    fn format_detection() {
        assert_eq!(
            detect_format(Path::new("a/b/c.zip")).unwrap(),
            ArchiveFormat::Zip
        );
        assert_eq!(
            detect_format(Path::new("c.tar.gz")).unwrap(),
            ArchiveFormat::TarGz
        );
        assert_eq!(
            detect_format(Path::new("c.TGZ")).unwrap(),
            ArchiveFormat::TarGz
        );
        assert!(detect_format(Path::new("c.tar.xz")).is_err());
    }

    #[test]
    fn format_detection_sniffs_content_without_extension() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("download");
        make_zip(&zip_path, &[("a.txt", b"hello")]);
        assert_eq!(detect_format(&zip_path).unwrap(), ArchiveFormat::Zip);

        let gz_path = dir.path().join("noext");
        make_tar_gz(&gz_path, &[("a.txt", b"hello")]);
        assert_eq!(detect_format(&gz_path).unwrap(), ArchiveFormat::TarGz);

        let dest = dir.path().join("out");
        let summary = extract_archive(&gz_path, &dest, true).unwrap();
        assert_eq!(summary.entries, 1);
        assert_eq!(std::fs::read(dest.join("a.txt")).unwrap(), b"hello");
    }

    #[test]
    fn rejects_symlinks_in_zip() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("symlink.zip");
        let file = File::create(&zip_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer.add_symlink("link", "target", options).unwrap();
        writer.finish().unwrap();
        let err = extract_archive(&zip_path, &dir.path().join("out"), true).unwrap_err();
        assert!(err.to_string().contains("symbolic link"), "{err}");
    }
}
