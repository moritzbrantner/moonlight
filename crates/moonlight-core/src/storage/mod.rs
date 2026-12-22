mod reader;
mod retention;
mod scan;
mod stats;
mod writer;

use crate::{run_matches_filter, ComparisonRun, ComparisonRunListItem, RunFilter, RunPage};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};
use tokio::{
    fs,
    sync::{Mutex, RwLock},
};
use uuid::Uuid;

pub use reader::JsonlStorageReader;
pub use retention::StorageOptions;
use retention::{atomic_write, retain_runs, serialize_runs_jsonl};
use scan::{
    load_runs_from_file, load_runs_from_signature, record_own_append, scan_directory,
    scan_jsonl_files, JsonlFileSignature,
};
use stats::StatsAccumulator;
pub use writer::RunWriter;

#[derive(Clone)]
pub struct Storage {
    write_path: PathBuf,
    scan_dir: PathBuf,
    writer: RunWriter,
    options: StorageOptions,
    insert_lock: Arc<Mutex<()>>,
    runs: Arc<RwLock<Vec<ComparisonRun>>>,
    scan_signature: Arc<Mutex<Vec<JsonlFileSignature>>>,
    retention_state: Arc<Mutex<RetentionState>>,
}

#[derive(Debug, Clone, Copy, Default)]
struct RetentionState {
    active_runs: usize,
    active_bytes: u64,
    active_modified: Option<SystemTime>,
}

impl RetentionState {
    fn exceeds(self, options: StorageOptions) -> bool {
        let exceeds_runs = options
            .retention_max_runs
            .is_some_and(|max_runs| self.active_runs > max_runs);
        let exceeds_bytes = options.retention_max_bytes.is_some_and(|max_bytes| {
            // Byte retention deliberately keeps one run even if that single JSON
            // record is larger than the configured byte budget.
            self.active_runs > 1 && self.active_bytes > max_bytes
        });
        exceeds_runs || exceeds_bytes
    }
}

async fn load_retention_state(
    write_path: &Path,
    options: StorageOptions,
) -> anyhow::Result<RetentionState> {
    if !options.is_configured() {
        return Ok(RetentionState::default());
    }

    let mut active_runs = Vec::new();
    load_runs_from_file(write_path, &mut active_runs).await?;
    let metadata = fs::metadata(write_path).await?;
    let active_bytes = metadata.len();
    Ok(RetentionState {
        active_runs: active_runs.len(),
        active_bytes,
        active_modified: metadata.modified().ok(),
    })
}

impl Storage {
    pub async fn load(write_path: PathBuf) -> anyhow::Result<Self> {
        Self::load_with_options(write_path, StorageOptions::default()).await
    }

    pub async fn load_with_options(
        write_path: PathBuf,
        options: StorageOptions,
    ) -> anyhow::Result<Self> {
        if let Some(parent) = write_path.parent() {
            fs::create_dir_all(parent).await?;
        }
        let scan_dir = scan_directory(&write_path);
        let scan_signature = scan_jsonl_files(&scan_dir).await?;
        let runs = load_runs_from_signature(&scan_signature).await?;
        let writer = RunWriter::open(write_path.clone()).await?;
        let retention_state = load_retention_state(&write_path, options).await?;

        Ok(Self {
            write_path,
            scan_dir,
            writer,
            options,
            insert_lock: Arc::new(Mutex::new(())),
            runs: Arc::new(RwLock::new(runs)),
            scan_signature: Arc::new(Mutex::new(scan_signature)),
            retention_state: Arc::new(Mutex::new(retention_state)),
        })
    }

    pub async fn insert(&self, run: ComparisonRun) -> anyhow::Result<()> {
        let _guard = self.insert_lock.lock().await;
        if self.options.is_configured() {
            let metadata = fs::metadata(&self.write_path).await?;
            let cached = *self.retention_state.lock().await;
            if cached.active_bytes != metadata.len()
                || cached.active_modified != metadata.modified().ok()
            {
                // Reopen as well: an external writer may have replaced the path atomically.
                self.writer.reopen(&self.write_path).await?;
                self.resynchronize_retention().await?;
            }
        }
        let appended_bytes = self.writer.append(&run).await?;
        self.writer.flush().await?;
        {
            // Same order as a reload: concurrent requests can finish out of order.
            let mut runs = self.runs.write().await;
            let index = runs.partition_point(|stored| stored.timestamp <= run.timestamp);
            runs.insert(index, run);
        }
        record_own_append(
            &mut *self.scan_signature.lock().await,
            &self.write_path,
            appended_bytes,
        )
        .await?;
        if self.options.is_configured() {
            let metadata = fs::metadata(&self.write_path).await?;
            let mut state = self.retention_state.lock().await;
            if metadata.len() == state.active_bytes + appended_bytes {
                state.active_runs += 1;
                state.active_bytes += appended_bytes;
                state.active_modified = metadata.modified().ok();
            } else {
                drop(state);
                self.resynchronize_retention().await?;
            }
        }
        self.apply_retention().await?;
        Ok(())
    }

    pub async fn refresh(&self) -> anyhow::Result<bool> {
        let _guard = self.insert_lock.lock().await;
        let scan_signature = scan_jsonl_files(&self.scan_dir).await?;
        {
            let current = self.scan_signature.lock().await;
            if *current == scan_signature {
                return Ok(false);
            }
        }

        let runs = load_runs_from_signature(&scan_signature).await?;
        let retention_state = load_retention_state(&self.write_path, self.options).await?;
        *self.runs.write().await = runs;
        *self.scan_signature.lock().await = scan_signature;
        *self.retention_state.lock().await = retention_state;
        Ok(true)
    }

    pub async fn list(&self) -> Vec<ComparisonRunListItem> {
        self.list_page(usize::MAX, 0).await
    }

    pub async fn list_page(&self, limit: usize, offset: usize) -> Vec<ComparisonRunListItem> {
        self.filtered_page(&RunFilter::default(), limit, offset)
            .await
            .items
    }

    pub async fn filtered_page(&self, filter: &RunFilter, limit: usize, offset: usize) -> RunPage {
        let runs = self.runs.read().await;
        let mut total = 0;
        let mut items = Vec::new();

        for run in runs
            .iter()
            .rev()
            .filter(|run| run_matches_filter(run, filter))
        {
            if total >= offset && items.len() < limit {
                items.push(ComparisonRunListItem::from(run));
            }
            total += 1;
        }

        let next_offset = (offset + items.len() < total).then_some(offset + items.len());
        RunPage {
            items,
            limit,
            offset,
            total,
            next_offset,
        }
    }

    pub async fn get(&self, id: Uuid) -> Option<ComparisonRun> {
        let runs = self.runs.read().await;
        runs.iter().find(|run| run.id == id).cloned()
    }

    pub async fn stats(&self) -> crate::StatsSummary {
        let runs = self.runs.read().await;
        let mut accumulator = StatsAccumulator::default();

        for run in runs.iter() {
            accumulator.record(run);
        }

        accumulator.finish()
    }

    async fn apply_retention(&self) -> anyhow::Result<()> {
        if !self.options.is_configured() || !self.retention_state.lock().await.exceeds(self.options)
        {
            return Ok(());
        }

        let mut active_runs = Vec::new();
        load_runs_from_file(&self.write_path, &mut active_runs).await?;
        active_runs.sort_by_key(|run| run.timestamp);

        let retained_runs = retain_runs(active_runs, self.options)?;
        let retained_content = serialize_runs_jsonl(&retained_runs)?;
        let retained_state = RetentionState {
            active_runs: retained_runs.len(),
            active_bytes: retained_content.len() as u64,
            active_modified: None,
        };

        atomic_write(&self.write_path, retained_content).await?;
        self.writer.reopen(&self.write_path).await?;
        *self.retention_state.lock().await = RetentionState {
            active_modified: fs::metadata(&self.write_path).await?.modified().ok(),
            ..retained_state
        };
        self.force_refresh().await?;
        Ok(())
    }

    async fn resynchronize_retention(&self) -> anyhow::Result<()> {
        self.force_refresh().await?;
        *self.retention_state.lock().await =
            load_retention_state(&self.write_path, self.options).await?;
        Ok(())
    }

    async fn force_refresh(&self) -> anyhow::Result<()> {
        let scan_signature = scan_jsonl_files(&self.scan_dir).await?;
        let runs = load_runs_from_signature(&scan_signature).await?;
        *self.runs.write().await = runs;
        *self.scan_signature.lock().await = scan_signature;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
