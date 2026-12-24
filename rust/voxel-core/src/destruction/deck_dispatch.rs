//! Exact integer jobs for the wet deck trial. Worker threads see immutable
//! packets only. The caller waits for both output ranges before publication.
use std::{
    ops::Range,
    sync::{mpsc, Arc},
    thread,
    time::Instant,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Kernel {
    Fracture,
    Deposit,
    Water,
}

impl Kernel {
    fn len(self, src: &[i32]) -> Option<usize> {
        match self {
            Self::Fracture if src.len() > 3 && src[0] > 0 && src[1] > 0 => Some(src.len() - 3),
            Self::Deposit if src.len() == 512 * 16 => Some(512),
            Self::Water if src.len() == 512 * 3 => Some(512),
            _ => None,
        }
    }

    fn evaluate(self, src: &[i32], range: Range<usize>) -> Vec<i32> {
        range
            .map(|i| match self {
                Self::Fracture => {
                    if src[3 + i] >= 0 {
                        0
                    } else {
                        1 + i32::from((i / src[1] as usize % src[0] as usize) as i32 >= src[2])
                    }
                }
                Self::Deposit => {
                    let mut out = 0;
                    for c in src[16 * i..16 * (i + 1)].chunks_exact(4) {
                        let word = |offset: usize| {
                            u64::from(c[offset] as u32) | (u64::from(c[offset + 1] as u32) << 32)
                        };
                        let sand = word(0);
                        let gravel = word(2);
                        let filled = sand | gravel;
                        let connected = filled & !filled.wrapping_add(1);
                        out += (sand & connected).count_ones()
                            + ((gravel & connected).count_ones() << 16);
                    }
                    out as i32
                }
                Self::Water => {
                    let k = i * 3;
                    let left = if i % 32 == 0 { 0 } else { src[k - 2] };
                    let back = if i < 32 { 0 } else { src[k - 94] };
                    src[k] + left + back - src[k + 1] - src[k + 2]
                }
            })
            .collect()
    }
}

struct Job {
    kernel: Kernel,
    src: Arc<Vec<i32>>,
    range: Range<usize>,
}

/// One persistent helper plus the submitting thread. At most one job is
/// outstanding. Dropping the owner closes the channel before joining.
pub struct Pair {
    send: Option<mpsc::SyncSender<Job>>,
    receive: mpsc::Receiver<Vec<i32>>,
    handle: Option<thread::JoinHandle<()>>,
}

impl Pair {
    pub fn start() -> std::io::Result<Self> {
        let (send, requests) = mpsc::sync_channel::<Job>(1);
        let (results, receive) = mpsc::sync_channel(1);
        let handle = thread::Builder::new()
            .name("deck-lane".into())
            .spawn(move || {
                while let Ok(j) = requests.recv() {
                    if results.send(j.kernel.evaluate(&j.src, j.range)).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            send: Some(send),
            receive,
            handle: Some(handle),
        })
    }
    fn map(&mut self, kernel: Kernel, input: Vec<i32>, n: usize) -> Option<Vec<i32>> {
        let src = Arc::new(input);
        let mid = n / 2;
        self.send
            .as_ref()?
            .send(Job {
                kernel,
                src: src.clone(),
                range: mid..n,
            })
            .ok()?;
        let mut out = kernel.evaluate(&src, 0..mid);
        out.extend(self.receive.recv().ok()?);
        Some(out)
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        drop(self.send.take());
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

pub type Compute<'a> = dyn FnMut(Kernel, &[i32], usize) -> Option<Vec<i32>> + 'a;
pub enum Backend<'a> {
    Direct,
    Packed,
    Two(&'a mut Pair),
    Compute(&'a mut Compute<'a>),
}

/// A route is local to one synchronous tick. An invalid reply falls back
/// to the packet reference and increments the rejection count.
pub struct Dispatch<'a> {
    backend: Backend<'a>,
    audit: bool,
    pub rejected: usize,
    pub calls: [u64; 3],
    pub ns: [u64; 3],
    pub bytes: [u64; 2],
}

impl<'a> Dispatch<'a> {
    pub fn new(backend: Backend<'a>, audit: bool) -> Self {
        Self {
            backend,
            audit,
            rejected: 0,
            calls: [0; 3],
            ns: [0; 3],
            bytes: [0; 2],
        }
    }

    pub(super) fn routed(&self) -> bool {
        !matches!(self.backend, Backend::Direct)
    }

    pub(super) fn run(&mut self, kernel: Kernel, input: Vec<i32>) -> Option<Vec<i32>> {
        let n = kernel.len(&input)?;
        let start = Instant::now();
        self.calls[kernel as usize] += 1;
        self.bytes[0] += 4 * input.len() as u64;
        self.bytes[1] += 4 * n as u64;
        let reference = || kernel.evaluate(&input, 0..n);
        let expected = self.audit.then(reference);
        let result = match &mut self.backend {
            Backend::Direct | Backend::Packed => reference(),
            Backend::Two(pair) => pair.map(kernel, input, n)?,
            Backend::Compute(compute) => {
                let value = compute(kernel, &input, n);
                match value {
                    Some(v)
                        if v.len() == n
                            && v.iter().all(|&x| match kernel {
                                Kernel::Fracture => (0..=2).contains(&x),
                                Kernel::Water => (0..=100_000_000).contains(&x),
                                Kernel::Deposit => {
                                    (0..=256).contains(&(x >> 16)) && (x & 65535) <= 256
                                }
                            }) =>
                    {
                        v
                    }
                    _ => {
                        self.rejected += 1;
                        reference()
                    }
                }
            }
        };
        self.ns[kernel as usize] += start.elapsed().as_nanos() as u64;
        if let Some(expected) = expected {
            if result != expected {
                self.rejected += 1;
                return Some(expected);
            }
        }
        Some(result)
    }
}
