//! One job on the writer and one replaceable, complete generation on the owner.
//! Neither the world nor a GPU handle ever crosses into the writer.
use crate::checkpoint;
use std::{
    io,
    path::Path,
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread::{self, JoinHandle},
    time::Instant,
};
use voxel_core::destruction::mine::{Mine, MineSnapshot};

struct Job {
    tick: u32,
    start: Instant,
    state: MineSnapshot,
}

struct Receipt {
    tick: u32,
    elapsed_ns: u128,
    result: io::Result<()>,
}

pub struct Writer {
    send: Option<SyncSender<Job>>,
    done: Receiver<Receipt>,
    thread: Option<JoinHandle<()>>,
    busy: bool,
    next: Option<Job>,
    pub confirmed: u32,
    pub latency_ns: u128,
    pub failure: Option<io::Error>,
}

impl Writer {
    pub fn start(dir: &Path, slot: usize, tick: u32, interrupt: bool) -> io::Result<Self> {
        let path = dir.to_owned();
        Self::spawn(slot, tick, move |job, slot| {
            let parts = job
                .state
                .encode()
                .ok_or_else(|| io::Error::other("invalid mine snapshot"))?;
            checkpoint::write_parts(&path, slot, parts, interrupt && job.tick == 38)
        })
    }

    fn spawn(
        mut slot: usize,
        tick: u32,
        mut write: impl FnMut(Job, usize) -> io::Result<()> + Send + 'static,
    ) -> io::Result<Self> {
        let (send, jobs) = mpsc::sync_channel::<Job>(1);
        let (acks, done) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("mine-save".into())
            .spawn(move || {
                while let Ok(job) = jobs.recv() {
                    let (tick, start) = (job.tick, job.start);
                    let result = write(job, 1 - slot);
                    // Failed writes and superseded snapshots never rotate the slots.
                    if result.is_ok() {
                        slot = 1 - slot;
                    }
                    if acks
                        .send(Receipt {
                            tick,
                            elapsed_ns: start.elapsed().as_nanos(),
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })?;
        Ok(Self {
            send: Some(send),
            done,
            thread: Some(thread),
            busy: false,
            next: None,
            confirmed: tick,
            latency_ns: 0,
            failure: None,
        })
    }

    pub fn submit(&mut self, mine: &Mine) -> io::Result<()> {
        self.next = Some(Job {
            start: Instant::now(),
            tick: mine.tick(),
            state: mine.freeze(),
        });
        self.poll()
    }

    fn dispatch(&mut self) -> io::Result<()> {
        if !self.busy {
            if let Some(job) = self.next.take() {
                self.send
                    .as_ref()
                    .ok_or_else(stopped)?
                    .try_send(job)
                    .map_err(|_| stopped())?;
                self.busy = true;
            }
        }
        Ok(())
    }

    fn receive(&mut self, receipt: Receipt) {
        self.busy = false;
        match receipt.result {
            Ok(()) => {
                self.confirmed = receipt.tick;
                self.latency_ns = receipt.elapsed_ns;
                self.failure = None;
            }
            Err(error) => {
                eprintln!("Mine save failed at tick {}: {error}", receipt.tick);
                self.failure = Some(error);
            }
        }
    }

    pub fn poll(&mut self) -> io::Result<()> {
        if self.busy {
            match self.done.try_recv() {
                Ok(receipt) => self.receive(receipt),
                Err(TryRecvError::Disconnected) => return Err(stopped()),
                Err(TryRecvError::Empty) => return Ok(()),
            }
        }
        self.dispatch()
    }

    fn drain(&mut self) -> io::Result<()> {
        while self.busy {
            let receipt = self.done.recv().map_err(|_| stopped())?;
            self.receive(receipt);
            self.dispatch()?;
        }
        Ok(())
    }

    pub fn flush(&mut self, mine: &Mine) -> io::Result<()> {
        self.drain()?;
        if self.failure.is_some() {
            // Explicit reload or shutdown retries the latest in-memory world once.
            self.submit(mine)?;
            self.drain()?;
        }
        if self.confirmed != mine.tick() {
            return Err(io::Error::other("latest mine edit is still unsaved"));
        }
        Ok(())
    }
}

fn stopped() -> io::Error {
    io::Error::other("mine writer stopped unexpectedly")
}

impl Drop for Writer {
    fn drop(&mut self) {
        let _ = self.drain();
        self.send.take();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::Gallery;
    use std::{fs, path::PathBuf, time::Duration};

    fn folder(case: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("riven-{case}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn burst_replaces_only_the_waiting_snapshot_and_preserves_the_previous_slot() {
        let dir = folder("burst");
        let mut mine = Mine::default();
        mine.focus(32, false).unwrap();
        checkpoint::save(&dir, &mine, 0).unwrap();
        let path = dir.clone();
        let (release, gate) = mpsc::channel();
        let mut writer = Writer::spawn(0, 0, move |job, slot| {
            if job.tick == 1 {
                gate.recv_timeout(Duration::from_secs(5)).unwrap();
            }
            checkpoint::write_parts(&path, slot, job.state.encode().unwrap(), false)
        })
        .unwrap();
        let mut first = Vec::new();
        for tick in 1..=24 {
            let at = [5 + (tick - 1) % 8, 1 + (tick - 1) / 8, 31];
            assert_eq!(mine.excavate(at, true), Some(1));
            mine.advance_play(tick as u32 - 1).unwrap();
            writer.submit(&mine).unwrap();
            if tick == 1 {
                first = mine.snapshot().unwrap();
            }
        }
        assert_eq!(writer.confirmed, 0);
        assert_eq!(writer.next.as_ref().unwrap().tick, 24);
        release.send(()).unwrap();
        writer.flush(&mine).unwrap();
        assert_eq!(writer.confirmed, 24);
        drop(writer);
        let (latest, slot) = checkpoint::load(&dir).unwrap().unwrap();
        assert_eq!(latest.snapshot(), mine.snapshot());
        assert_eq!(slot, 0);
        fs::write(dir.join("shift.0"), [0; 5]).unwrap();
        assert_eq!(
            checkpoint::load(&dir)
                .unwrap()
                .unwrap()
                .0
                .snapshot()
                .unwrap(),
            first
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_reload_keeps_live_edits_and_retries_without_rotating() {
        let dir = folder("retry");
        let mut world = Gallery::load(&dir, false, false, true).unwrap();
        world.enable_writer(&dir, false).unwrap();
        fs::create_dir(dir.join("shift.tmp")).unwrap();
        world.strike([7, 5, 31], true, &dir).unwrap();
        let edited = world.fingerprint();
        assert!(world.reload(&dir, true).is_err());
        assert_eq!(world.tick(), 28);
        assert_eq!(world.fingerprint(), edited);
        let state = world.writer.as_ref().unwrap();
        assert!(state.failure.is_some());
        assert_eq!(state.confirmed, 27);
        assert_eq!(checkpoint::load(&dir).unwrap().unwrap().0.tick(), 27);
        fs::remove_dir(dir.join("shift.tmp")).unwrap();
        world.reload(&dir, true).unwrap();
        assert_eq!(world.tick(), 28);
        assert_eq!(world.fingerprint(), edited);
        assert_eq!(checkpoint::load(&dir).unwrap().unwrap().1, 1);
        world.strike([7, 5, 32], true, &dir).unwrap();
        drop(world);
        assert_eq!(checkpoint::load(&dir).unwrap().unwrap().0.tick(), 29);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn writer_disconnect_never_acknowledges_a_generation() {
        let mut mine = Mine::default();
        mine.advance_play(0).unwrap();
        let mut writer = Writer::spawn(0, 0, |_, _| panic!("test disconnect")).unwrap();
        writer.submit(&mine).unwrap();
        assert!(writer.flush(&mine).is_err());
        assert_eq!(writer.confirmed, 0);
    }
}
