//! Collect fixed-size loopback hellos without holding up other candidates.
use std::io::{self, Read};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

const HELLO_SIZE: usize = 5 * size_of::<u32>();
const MAX_PENDING: usize = 32;
const JOIN_TIMEOUT: Duration = Duration::from_secs(90);

struct Pending {
    socket: TcpStream,
    deadline: Instant,
    bytes: [u8; HELLO_SIZE],
    read: usize,
}

impl Pending {
    fn read(&mut self) -> io::Result<bool> {
        match self.socket.read(&mut self.bytes[self.read..]) {
            Ok(0) => Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                self.read += n;
                Ok(self.read == self.bytes.len())
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }

    fn finish(self, timeout: Duration) -> io::Result<([u32; 5], TcpStream)> {
        let mut words = [0; 5];
        for (word, bytes) in words.iter_mut().zip(self.bytes.chunks_exact(4)) {
            *word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
        self.socket.set_nodelay(true)?;
        self.socket.set_read_timeout(Some(timeout))?;
        self.socket.set_write_timeout(Some(timeout))?;
        self.socket.set_nonblocking(false)?;
        Ok((words, self.socket))
    }
}

pub struct Hellos {
    listener: TcpListener,
    deadline: Instant,
    client_timeout: Duration,
    pending: Vec<Pending>,
}

impl Hellos {
    pub fn bind(port: u16, client_timeout: Duration) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            deadline: Instant::now() + JOIN_TIMEOUT,
            client_timeout,
            pending: Vec::new(),
        })
    }

    pub fn next(&mut self) -> io::Result<([u32; 5], TcpStream)> {
        loop {
            let now = Instant::now();
            if now >= self.deadline {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "join timeout"));
            }

            let mut index = 0;
            while index < self.pending.len() {
                let candidate = &mut self.pending[index];
                if now >= candidate.deadline {
                    self.pending.remove(index);
                    continue;
                }
                match candidate.read() {
                    Ok(false) => index += 1,
                    Ok(true) => {
                        let candidate = self.pending.remove(index);
                        if let Ok(hello) = candidate.finish(self.client_timeout) {
                            return Ok(hello);
                        }
                    }
                    Err(_) => {
                        self.pending.remove(index);
                    }
                }
            }

            match self.listener.accept() {
                Ok((socket, _)) => {
                    if socket.set_nonblocking(true).is_ok() {
                        if self.pending.len() == MAX_PENDING {
                            self.pending.remove(0);
                        }
                        self.pending.push(Pending {
                            socket,
                            deadline: now + self.client_timeout,
                            bytes: [0; HELLO_SIZE],
                            read: 0,
                        });
                    }
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::Interrupted
                            | io::ErrorKind::ConnectionAborted
                    ) =>
                {
                    std::thread::sleep(Duration::from_millis(3));
                }
                Err(e) => return Err(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn slow_and_disconnected_candidates_do_not_block_a_complete_hello() -> io::Result<()> {
        let mut hellos = Hellos::bind(0, Duration::from_secs(15))?;
        hellos.deadline = Instant::now() + Duration::from_secs(2);
        let address = hellos.listener.local_addr()?;
        let mut slow = TcpStream::connect(address)?;
        slow.write_all(&[1, 0])?;
        drop(TcpStream::connect(address)?);
        let mut ready = TcpStream::connect(address)?;
        let words = [2_u32, 800, 4, 710, 0];
        for word in words {
            ready.write_all(&word.to_le_bytes())?;
        }
        assert_eq!(hellos.next()?.0, words);
        slow.write_all(&[0; HELLO_SIZE - 2])?;
        assert_eq!(hellos.next()?.0, [1, 0, 0, 0, 0]);
        Ok(())
    }
}
