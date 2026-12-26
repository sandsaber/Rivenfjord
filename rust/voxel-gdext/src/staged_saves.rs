//! The staged saves of a `VoxelStreamRegionFiles`: its core stream, and the
//! threads that move committed blocks into the region files.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use godot::prelude::*;
use voxel_core::streams::{
    OpenedSaves, RegionFilesStream, StagedStream, StreamResult, VoxelStream, VoxelStreamError,
};

struct Staged {
    stream: Arc<StagedStream>,
    /// The region files the saves are staged for.
    files: Arc<RegionFilesStream>,
    workers: Vec<JoinHandle<()>>,
    failures: Arc<Mutex<Vec<String>>>,
}

impl Drop for Staged {
    fn drop(&mut self) {
        for worker in self.workers.drain(..) {
            // A panic was printed by its thread. The log has the blocks.
            let _ = worker.join();
        }
        self.report();
    }
}

impl Staged {
    fn report(&self) {
        for failure in lock(&self.failures).drain(..) {
            godot_error!("VoxelStreamRegionFiles.commit_save: {failure}");
        }
    }
}

#[derive(Default)]
pub(crate) struct StagedSaves(Mutex<Option<Staged>>);

impl StagedSaves {
    /// Stage what is saved into `files` from here on.
    pub(crate) fn open(
        &self,
        files: Arc<RegionFilesStream>,
        number: u64,
        blocks: Option<u64>,
        keep: bool,
    ) -> StreamResult<OpenedSaves> {
        // The saves of the last world end before the next one starts.
        lock(&self.0).take();
        files
            .lock_for_writing()
            .map_err(|error| VoxelStreamError::Io(error.to_string()))?;
        let directory = files.directory().to_owned();
        let (stream, state) = StagedStream::open(files.clone(), &directory, number, blocks, keep)?;
        *lock(&self.0) = Some(Staged {
            stream: Arc::new(stream),
            files,
            workers: Vec::new(),
            failures: Arc::default(),
        });
        Ok(state)
    }

    /// The stream a terrain pages through: the staged one over `files`, or
    /// `files` itself.
    pub(crate) fn over(&self, files: Arc<RegionFilesStream>) -> Arc<dyn VoxelStream> {
        match lock(&self.0).as_ref() {
            Some(staged) if Arc::ptr_eq(&staged.files, &files) => staged.stream.clone(),
            _ => files,
        }
    }

    /// `files` are the region files of the stream as it is now.
    pub(crate) fn prepare(&self, files: &Arc<RegionFilesStream>) -> Result<u64, String> {
        let staged = lock(&self.0);
        let staged = staged.as_ref().ok_or(NOT_OPEN)?;
        if !Arc::ptr_eq(&staged.files, files) {
            return Err("a property of the stream changed after open_saves".into());
        }
        staged.report();
        staged.stream.prepare().map_err(|error| error.to_string())
    }

    pub(crate) fn commit(&self, number: u64) -> Result<(), String> {
        let mut staged = lock(&self.0);
        let staged = staged.as_mut().ok_or(NOT_OPEN)?;
        staged.report();
        staged
            .stream
            .commit(number)
            .map_err(|error| error.to_string())?;
        let (stream, failures) = (staged.stream.clone(), staged.failures.clone());
        let apply = move || {
            if let Err(error) = stream.apply_committed() {
                lock(&failures).push(format!("{error}. The blocks stay in their log"));
            }
        };
        staged.workers.retain(|worker| !worker.is_finished());
        // Without a thread the next commit or the next start applies it.
        match std::thread::Builder::new()
            .name("voxel saves".into())
            .spawn(apply)
        {
            Ok(worker) => staged.workers.push(worker),
            Err(error) => godot_warn!("VoxelStreamRegionFiles.commit_save: {error}"),
        }
        Ok(())
    }
}

const NOT_OPEN: &str = "call open_saves first";

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
