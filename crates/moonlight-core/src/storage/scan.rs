use crate::ComparisonRun;
use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};
use tokio::{
    fs,
    io::{AsyncBufReadExt, BufReader as TokioBufReader},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct JsonlFileSignature {
    pub path: PathBuf,
    len: u64,
    modified: Option<SystemTime>,
}

/// Directory whose JSONL files are loaded. The parent of a bare file name is an
/// empty path, which cannot be scanned.
pub(super) fn scan_directory(write_path: &Path) -> PathBuf {
    write_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}

/// Accounts for a record this process appended and already holds in memory, so
/// the next refresh does not parse every file again. Any other change to the
/// file leaves the signature stale, and the refresh reloads.
pub(super) async fn record_own_append(
    signature: &mut Vec<JsonlFileSignature>,
    write_path: &Path,
    appended_bytes: u64,
) -> anyhow::Result<()> {
    let metadata = fs::metadata(write_path).await?;
    let known = signature
        .iter()
        .position(|file| file.path.file_name() == write_path.file_name());
    let previous_len = known.map_or(0, |index| signature[index].len);
    if metadata.len() != previous_len + appended_bytes {
        return Ok(());
    }
    let modified = metadata.modified().ok();
    if let Some(index) = known {
        signature[index].len = metadata.len();
        signature[index].modified = modified;
    } else if let Some(name) = write_path.file_name() {
        signature.push(JsonlFileSignature {
            path: scan_directory(write_path).join(name),
            len: metadata.len(),
            modified,
        });
        signature.sort_by(|left, right| left.path.cmp(&right.path));
    }
    Ok(())
}

pub(super) async fn load_runs_from_signature(
    signature: &[JsonlFileSignature],
) -> anyhow::Result<Vec<ComparisonRun>> {
    let mut runs = Vec::new();
    for file in signature {
        load_runs_from_file(&file.path, &mut runs).await?;
    }
    runs.sort_by_key(|run| run.timestamp);
    Ok(runs)
}

pub(super) async fn scan_jsonl_files(scan_dir: &Path) -> anyhow::Result<Vec<JsonlFileSignature>> {
    let mut signature = Vec::new();
    if !fs::try_exists(scan_dir).await? {
        return Ok(signature);
    }

    let mut entries = fs::read_dir(scan_dir).await?;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("jsonl") {
            continue;
        }
        let metadata = entry.metadata().await?;
        signature.push(JsonlFileSignature {
            path,
            len: metadata.len(),
            modified: metadata.modified().ok(),
        });
    }

    signature.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(signature)
}

pub(super) async fn load_runs_from_file(
    path: &Path,
    runs: &mut Vec<ComparisonRun>,
) -> anyhow::Result<()> {
    let file = fs::File::open(path).await?;
    let mut lines = TokioBufReader::new(file).lines();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<ComparisonRun>(&line) {
            Ok(run) => runs.push(run),
            Err(error) => warn_corrupt_line(path, &error),
        }
    }
    Ok(())
}

pub(super) fn warn_corrupt_line(path: &Path, error: &serde_json::Error) {
    tracing::warn!(
        path = %path.display(),
        error = %error,
        "skipping corrupt moonlight JSONL run in {}: {error}",
        path.display()
    );
}
