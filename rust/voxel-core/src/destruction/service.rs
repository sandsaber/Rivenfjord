//! Bounded CPU work queue and immutable mesh template cache. No engine objects
//! cross the queue. Dropping the service drains workers before library unload.
use super::archive::{fingerprint, secondary_uv_key};
use super::source::{SourceMesh, SourceTriangle};
use super::volume::Blueprint;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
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

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    hash: u64,
    secondary_uv: u64,
    pitch: u32,
    margin: i32,
    adaptive: bool,
}
struct Entry {
    key: Key,
    bytes: usize,
    base: Arc<Blueprint>,
}
type Baked = Result<Arc<Blueprint>, &'static str>;

#[derive(Default)]
struct Cache {
    entries: VecDeque<Entry>,
    bytes: usize,
    pending: HashMap<Key, Arc<OnceLock<Baked>>>,
}
impl Cache {
    fn fetch(&mut self, key: Key) -> Option<Arc<Blueprint>> {
        let at = self.entries.iter().position(|entry| entry.key == key)?;
        let entry = self.entries.remove(at)?;
        let base = entry.base.clone();
        self.entries.push_back(entry);
        Some(base)
    }

    fn insert(&mut self, key: Key, base: &Arc<Blueprint>) {
        let bytes = base.sample_count() * 2 + base.source().triangles().len() * 256;
        const LIMIT: usize = 96 * 1024 * 1024;
        if bytes > LIMIT {
            return;
        }
        while self.bytes + bytes > LIMIT || self.entries.len() >= 256 {
            let Some(old) = self.entries.pop_front() else {
                break;
            };
            self.bytes -= old.bytes;
        }
        self.entries.push_back(Entry {
            key,
            bytes,
            base: base.clone(),
        });
        self.bytes += bytes;
    }
}

/// Only the worker doing the bake owns this guard. On unwind its initial
/// error wakes every waiting worker without caching a failed result.
struct ActiveBake<'a> {
    cache: &'a Mutex<Cache>,
    key: Key,
    slot: Arc<OnceLock<Baked>>,
    result: Baked,
}

impl Drop for ActiveBake<'_> {
    fn drop(&mut self) {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self.slot.set(self.result.clone());
        // A clear may already have admitted another bake of the same key.
        if cache
            .pending
            .get(&self.key)
            .is_some_and(|p| Arc::ptr_eq(p, &self.slot))
        {
            cache.pending.remove(&self.key);
            if let Ok(base) = &self.result {
                cache.insert(self.key, base);
            }
        }
    }
}

#[derive(Default)]
pub struct Templates(Mutex<Cache>);
impl Templates {
    /// Simultaneous requests for the same key share one bake. The second
    /// return value is true when reusing a pending or completed template.
    pub fn prepare(
        &self,
        triangles: Vec<SourceTriangle>,
        pitch: f32,
        margin: i32,
        adaptive: bool,
    ) -> Result<(Arc<Blueprint>, bool), &'static str> {
        let key = Key {
            hash: fingerprint(&triangles),
            secondary_uv: secondary_uv_key(&triangles),
            pitch: pitch.to_bits(),
            margin,
            adaptive,
        };
        self.get_or_bake(key, move || {
            let source = Arc::new(SourceMesh::new(triangles)?);
            Blueprint::prepare(source, pitch, margin, adaptive, key.hash).map(Arc::new)
        })
    }

    fn get_or_bake(
        &self,
        key: Key,
        bake: impl FnOnce() -> Baked,
    ) -> Result<(Arc<Blueprint>, bool), &'static str> {
        let mut cache = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(base) = cache.fetch(key) {
            return Ok((base, true));
        }
        if let Some(slot) = cache.pending.get(&key).cloned() {
            drop(cache);
            drop(bake); // Release the duplicate input mesh before waiting.
            return slot.wait().clone().map(|base| (base, true));
        }
        let slot = Arc::default();
        cache.pending.insert(key, Arc::clone(&slot));
        drop(cache);
        let mut active = ActiveBake {
            cache: &self.0,
            key,
            slot,
            result: Err("template worker stopped"),
        };
        active.result = bake();
        active.result.clone().map(|base| (base, false))
    }

    /// Detach pending bakes too. Their current callers still get the result.
    pub fn clear(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Cache::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const KEY: Key = Key {
        hash: 1,
        secondary_uv: 0,
        pitch: 0.1f32.to_bits(),
        margin: 0,
        adaptive: false,
    };
    const TIMEOUT: Duration = Duration::from_secs(10);

    #[test]
    fn duplicate_waits_for_failure_or_unwind_while_other_keys_proceed() {
        for unwind in [false, true] {
            let cache = &Templates::default();
            thread::scope(|scope| {
                let (started, ready) = mpsc::channel();
                let (release, resume) = mpsc::channel();
                let owner = scope.spawn(move || {
                    cache.get_or_bake(KEY, || {
                        started.send(()).unwrap();
                        resume.recv_timeout(TIMEOUT).unwrap();
                        assert!(!unwind, "interrupted bake");
                        Err("invalid mesh")
                    })
                });
                ready.recv_timeout(TIMEOUT).unwrap();
                // A waiting caller drops its unused input before blocking.
                // Use that handoff to guarantee overlap without sleeps.
                let (input, dropped) = mpsc::channel::<()>();
                let duplicate = scope.spawn(move || {
                    cache.get_or_bake(KEY, move || {
                        drop(input);
                        panic!("duplicate bake");
                    })
                });
                assert_eq!(
                    dropped.recv_timeout(TIMEOUT),
                    Err(mpsc::RecvTimeoutError::Disconnected)
                );
                let other = Key { margin: 1, ..KEY };
                assert_eq!(
                    cache.get_or_bake(other, || Err("other")).unwrap_err(),
                    "other"
                );
                release.send(()).unwrap();
                assert_eq!(owner.join().is_err(), unwind);
                let expected = if unwind {
                    "template worker stopped"
                } else {
                    "invalid mesh"
                };
                assert_eq!(duplicate.join().unwrap().unwrap_err(), expected);
                assert_eq!(
                    cache.get_or_bake(KEY, || Err("retry")).unwrap_err(),
                    "retry"
                );
                assert!(cache.0.lock().unwrap().pending.is_empty());
            });
        }
    }

    #[test]
    fn finishing_a_cleared_bake_preserves_its_replacement() {
        let cache = &Templates::default();
        thread::scope(|scope| {
            let (started, ready) = mpsc::channel();
            let (release, resume) = mpsc::channel();
            let old = scope.spawn(move || {
                cache.get_or_bake(KEY, || {
                    started.send(()).unwrap();
                    resume.recv_timeout(TIMEOUT).unwrap();
                    Err("old")
                })
            });
            ready.recv_timeout(TIMEOUT).unwrap();
            cache.clear();
            let replacement = cache.get_or_bake(KEY, || {
                release.send(()).unwrap();
                assert_eq!(old.join().unwrap().unwrap_err(), "old");
                assert!(cache.0.lock().unwrap().pending.contains_key(&KEY));
                Err("new")
            });
            assert_eq!(replacement.unwrap_err(), "new");
        });
    }
}
