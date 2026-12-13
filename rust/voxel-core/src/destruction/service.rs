//! Bounded CPU work queue and immutable mesh template cache. No engine objects
//! cross the queue. Dropping the service drains workers before library unload.
use super::archive::fingerprint;
use super::source::{SourceMesh, SourceTriangle};
use super::volume::Blueprint;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

const MAX_INPUT_BYTES: usize = 256 * 1024 * 1024;
struct Reservation(Arc<AtomicUsize>, usize);
impl Drop for Reservation {
    fn drop(&mut self) {
        self.0.fetch_sub(self.1, Ordering::Relaxed);
    }
}

type Job = Box<dyn FnOnce() + Send + 'static>;
pub struct Workers {
    sender: Option<mpsc::SyncSender<Job>>,
    handles: Vec<thread::JoinHandle<()>>,
    outstanding: Arc<AtomicUsize>,
}

impl Workers {
    pub fn new(threads: usize) -> Result<Self, &'static str> {
        let (sender, receiver) = mpsc::sync_channel::<Job>(32);
        let shared = Arc::new(Mutex::new(receiver));
        let mut pool = Self {
            sender: Some(sender),
            handles: Vec::new(),
            outstanding: Arc::default(),
        };
        for i in 0..threads.clamp(1, 8) {
            let receiver = shared.clone();
            let handle = thread::Builder::new()
                .name(format!("RivenBake-{i}"))
                .spawn(move || loop {
                    let job = receiver.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    let Ok(job) = job else {
                        break;
                    };
                    job();
                })
                .map_err(|_| "could not start destruction worker")?;
            pool.handles.push(handle);
        }
        Ok(pool)
    }
    pub fn submit<T: Send + 'static>(
        &self,
        job: impl FnOnce() -> T + Send + 'static,
    ) -> Result<mpsc::Receiver<T>, &'static str> {
        self.submit_sized(0, job)
    }
    pub fn submit_sized<T: Send + 'static>(
        &self,
        bytes: usize,
        job: impl FnOnce() -> T + Send + 'static,
    ) -> Result<mpsc::Receiver<T>, &'static str> {
        self.outstanding
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                n.checked_add(bytes).filter(|v| *v <= MAX_INPUT_BYTES)
            })
            .map_err(|_| "destruction queue byte limit exceeded")?;
        let lease = Reservation(self.outstanding.clone(), bytes);
        let (tx, rx) = mpsc::channel();
        self.sender
            .as_ref()
            .ok_or("pool stopped")?
            .try_send(Box::new(move || {
                let _lease = lease;
                let _ = tx.send(job());
            }))
            .map_err(|_| "destruction queue full")?;
        Ok(rx)
    }
}
impl Drop for Workers {
    fn drop(&mut self) {
        self.sender.take();
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    hash: u64,
    pitch: u32,
    margin: i32,
    adaptive: bool,
}
struct Entry {
    key: Key,
    bytes: usize,
    base: Arc<Blueprint>,
}
#[derive(Default)]
struct Cache {
    entries: VecDeque<Entry>,
    bytes: usize,
}
impl Cache {
    fn fetch(&mut self, key: Key) -> Option<Arc<Blueprint>> {
        let at = self.entries.iter().position(|entry| entry.key == key)?;
        let entry = self.entries.remove(at)?;
        let base = entry.base.clone();
        self.entries.push_back(entry);
        Some(base)
    }
}

#[derive(Default)]
pub struct Templates(Mutex<Cache>);
impl Templates {
    /// Bake outside the cache lock. If two workers finish the same model
    /// concurrently, both instances converge on the first published field.
    pub fn prepare(
        &self,
        triangles: Vec<SourceTriangle>,
        pitch: f32,
        margin: i32,
        adaptive: bool,
    ) -> Result<(Arc<Blueprint>, bool), &'static str> {
        let key = Key {
            hash: fingerprint(&triangles),
            pitch: pitch.to_bits(),
            margin,
            adaptive,
        };
        if let Some(base) = self.0.lock().unwrap_or_else(|e| e.into_inner()).fetch(key) {
            return Ok((base, true));
        }
        let source = Arc::new(SourceMesh::new(triangles)?);
        let base = Arc::new(Blueprint::prepare(
            source, pitch, margin, adaptive, key.hash,
        )?);
        let bytes = base.sample_count() * 2 + base.source().triangles().len() * 256;
        const LIMIT: usize = 96 * 1024 * 1024;
        if bytes <= LIMIT {
            let mut cache = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(previous) = cache.fetch(key) {
                return Ok((previous, true));
            }
            while cache.bytes + bytes > LIMIT || cache.entries.len() >= 256 {
                let Some(old) = cache.entries.pop_front() else {
                    break;
                };
                cache.bytes -= old.bytes;
            }
            cache.entries.push_back(Entry {
                key,
                bytes,
                base: base.clone(),
            });
            cache.bytes += bytes;
        }
        Ok((base, false))
    }
    pub fn clear(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Cache::default();
    }
}
