use crate::controller::button_state::ButtonState;
use crate::controller::controller_addresses::ControllerAddresses;
use rusb2snes::{SyncClient, USB2SnesEndpoint};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

const RETRY_DELAY: Duration = Duration::from_secs(1);
const POLL_DELAY: Duration = Duration::from_millis(16);
const STALL_TIMEOUT: Duration = Duration::from_secs(5);
/// `rusb2snes` sets no socket timeouts, so a stuck worker cannot be interrupted, only replaced.
/// Once this many are stuck, replacements slow down to limit how fast threads pile up.
const MAX_STALLED_WORKERS: usize = 4;
const SLOW_RETRY_FACTOR: u32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionStatus {
    Connecting,
    NoEndpoint,
    NoDevice,
    Connected,
    ReadFailed,
    NotResponding,
    PollingStopped,
}

impl ConnectionStatus {
    pub fn message(self) -> Option<&'static str> {
        match self {
            Self::Connecting => Some("Connecting to usb2snes..."),
            Self::NoEndpoint => Some("Not connected to usb2snes websocket"),
            Self::NoDevice => Some("No usb2snes device attached"),
            Self::Connected => None,
            Self::ReadFailed => Some("Unable to read controller memory; check device and layout"),
            Self::NotResponding => Some("usb2snes is not responding"),
            Self::PollingStopped => Some("USB polling stopped unexpectedly"),
        }
    }
}

#[derive(Clone, Copy)]
pub struct PollSnapshot {
    pub buttons: ButtonState,
    pub status: ConnectionStatus,
}

enum Command {
    SetAddresses(ControllerAddresses),
    Stop,
}

trait UsbClient {
    fn connect(&mut self) -> Result<(), ConnectionStatus>;
    fn poll(&mut self, addresses: ControllerAddresses) -> Result<ButtonState, ()>;
}

struct RusbClient {
    endpoint: USB2SnesEndpoint,
    client: Option<SyncClient>,
}

impl UsbClient for RusbClient {
    fn connect(&mut self) -> Result<(), ConnectionStatus> {
        let mut client = SyncClient::connect(&self.endpoint).map_err(|error| {
            log::debug!("Failed to connect to usb2snes: {}", error);
            ConnectionStatus::NoEndpoint
        })?;
        client.set_name("SnITCH".to_string()).map_err(|error| {
            log::warn!("Failed to set usb2snes client name: {}", error);
            ConnectionStatus::NoEndpoint
        })?;
        let devices = client.list_device().map_err(|error| {
            log::warn!("Failed to list usb2snes devices: {}", error);
            ConnectionStatus::NoEndpoint
        })?;
        let device = devices.first().ok_or(ConnectionStatus::NoDevice)?;
        client.attach(device).map_err(|error| {
            log::warn!("Failed to attach to usb2snes device: {}", error);
            ConnectionStatus::NoDevice
        })?;
        log::debug!("Attached to {}", device);
        self.client = Some(client);
        Ok(())
    }

    fn poll(&mut self, addresses: ControllerAddresses) -> Result<ButtonState, ()> {
        let client = self.client.as_mut().expect("connected client missing");
        match addresses.pushed(client) {
            Ok(buttons) => Ok(buttons),
            Err(error) => {
                log::debug!("Failed to read controller state: {}", error);
                self.client = None;
                Err(())
            }
        }
    }
}

struct Shared {
    snapshot: PollSnapshot,
    busy_since: Option<Instant>,
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().expect("USB snapshot lock poisoned")
}

struct Worker {
    commands: mpsc::Sender<Command>,
    shared: Arc<Mutex<Shared>>,
    thread: thread::JoinHandle<()>,
}

impl Worker {
    fn spawn(
        mut client: impl UsbClient + Send + 'static,
        mut addresses: ControllerAddresses,
        status: ConnectionStatus,
        retry_delay: Duration,
        poll_delay: Duration,
    ) -> std::io::Result<Self> {
        let (commands, receiver) = mpsc::channel();
        let shared = Arc::new(Mutex::new(Shared {
            snapshot: PollSnapshot {
                buttons: ButtonState::default(),
                status,
            },
            busy_since: None,
        }));
        let worker_shared = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("usb-polling".into())
            .spawn(move || {
                let mut connected = false;
                loop {
                    lock(&worker_shared).busy_since = Some(Instant::now());
                    let connection = if connected { Ok(()) } else { client.connect() };
                    let (buttons, status, delay) = match connection {
                        Ok(()) => match client.poll(addresses) {
                            Ok(buttons) => {
                                if !connected {
                                    log::info!("Connected to usb2snes device");
                                }
                                connected = true;
                                (buttons, ConnectionStatus::Connected, poll_delay)
                            }
                            Err(()) => {
                                connected = false;
                                (
                                    ButtonState::default(),
                                    ConnectionStatus::ReadFailed,
                                    retry_delay,
                                )
                            }
                        },
                        Err(status) => (ButtonState::default(), status, retry_delay),
                    };
                    *lock(&worker_shared) = Shared {
                        snapshot: PollSnapshot { buttons, status },
                        busy_since: None,
                    };
                    match receiver.recv_timeout(delay) {
                        Ok(Command::SetAddresses(new_addresses)) => {
                            addresses = new_addresses;
                            lock(&worker_shared).snapshot.buttons = ButtonState::default();
                        }
                        Ok(Command::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                }
            })?;
        Ok(Self {
            commands,
            shared,
            thread,
        })
    }
}

type SpawnWorker = Box<dyn FnMut(ControllerAddresses, ConnectionStatus) -> std::io::Result<Worker>>;

pub struct UsbPolling {
    worker: Worker,
    spawn_worker: SpawnWorker,
    addresses: ControllerAddresses,
    stall_timeout: Duration,
    stalled: Vec<thread::JoinHandle<()>>,
}

impl UsbPolling {
    pub fn start(
        endpoint: USB2SnesEndpoint,
        addresses: ControllerAddresses,
    ) -> std::io::Result<Self> {
        Self::start_with(
            move || RusbClient {
                endpoint: endpoint.clone(),
                client: None,
            },
            addresses,
            RETRY_DELAY,
            POLL_DELAY,
            STALL_TIMEOUT,
        )
    }

    fn start_with<C: UsbClient + Send + 'static>(
        mut new_client: impl FnMut() -> C + 'static,
        addresses: ControllerAddresses,
        retry_delay: Duration,
        poll_delay: Duration,
        stall_timeout: Duration,
    ) -> std::io::Result<Self> {
        let mut spawn_worker: SpawnWorker = Box::new(move |addresses, status| {
            Worker::spawn(new_client(), addresses, status, retry_delay, poll_delay)
        });
        Ok(Self {
            worker: spawn_worker(addresses, ConnectionStatus::Connecting)?,
            spawn_worker,
            addresses,
            stall_timeout,
            stalled: Vec::new(),
        })
    }

    pub fn set_addresses(&mut self, addresses: ControllerAddresses) -> Result<(), &'static str> {
        self.addresses = addresses;
        self.worker
            .commands
            .send(Command::SetAddresses(addresses))
            .map_err(|_| "USB polling stopped unexpectedly")
    }

    pub fn snapshot(&mut self) -> PollSnapshot {
        if self.worker.thread.is_finished() {
            return PollSnapshot {
                buttons: ButtonState::default(),
                status: ConnectionStatus::PollingStopped,
            };
        }
        let (snapshot, busy_for) = {
            let shared = lock(&self.worker.shared);
            let busy_for = shared.busy_since.map(|since| since.elapsed());
            (shared.snapshot, busy_for)
        };
        let Some(busy_for) = busy_for.filter(|busy_for| *busy_for >= self.stall_timeout) else {
            return snapshot;
        };
        self.replace_stalled_worker(busy_for);
        PollSnapshot {
            buttons: ButtonState::default(),
            status: ConnectionStatus::NotResponding,
        }
    }

    fn replace_stalled_worker(&mut self, busy_for: Duration) {
        self.stalled.retain(|thread| !thread.is_finished());
        if self.stalled.len() >= MAX_STALLED_WORKERS
            && busy_for < self.stall_timeout * SLOW_RETRY_FACTOR
        {
            return;
        }
        match (self.spawn_worker)(self.addresses, ConnectionStatus::NotResponding) {
            // Dropping the old command sender makes the stuck worker exit if it ever unblocks.
            Ok(worker) => self
                .stalled
                .push(std::mem::replace(&mut self.worker, worker).thread),
            Err(error) => log::error!("Failed to restart USB polling: {}", error),
        }
    }
}

impl Drop for UsbPolling {
    fn drop(&mut self) {
        let _ = self.worker.commands.send(Command::Stop);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::pressed::Pressed;
    use std::sync::atomic::{AtomicUsize, Ordering};

    impl UsbPolling {
        fn start_with_client(
            client: impl UsbClient + Send + 'static,
            addresses: ControllerAddresses,
            retry_delay: Duration,
            poll_delay: Duration,
        ) -> std::io::Result<Self> {
            let mut client = Some(client);
            Self::start_with(
                move || client.take().expect("test client is single use"),
                addresses,
                retry_delay,
                poll_delay,
                Duration::from_secs(10),
            )
        }
    }

    struct FakeClient {
        mode: Arc<AtomicUsize>,
        polls: Arc<AtomicUsize>,
    }

    impl UsbClient for FakeClient {
        fn connect(&mut self) -> Result<(), ConnectionStatus> {
            if self.mode.load(Ordering::SeqCst) == 1 {
                Ok(())
            } else {
                Err(ConnectionStatus::NoDevice)
            }
        }

        fn poll(&mut self, _: ControllerAddresses) -> Result<ButtonState, ()> {
            self.polls.fetch_add(1, Ordering::SeqCst);
            if self.mode.load(Ordering::SeqCst) == 1 {
                Ok(ButtonState::from_le_bytes([0x80, 0]))
            } else {
                Err(())
            }
        }
    }

    fn wait_for(polling: &mut UsbPolling, predicate: impl Fn(PollSnapshot) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !predicate(polling.snapshot()) {
            assert!(Instant::now() < deadline, "timed out waiting for USB state");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn no_device_is_visible_and_worker_recovers_after_connection_and_disconnection() {
        let mode = Arc::new(AtomicUsize::new(0));
        let polls = Arc::new(AtomicUsize::new(0));
        let mut polling = UsbPolling::start_with_client(
            FakeClient {
                mode: Arc::clone(&mode),
                polls: Arc::clone(&polls),
            },
            ControllerAddresses {
                address_low: 0,
                address_high: 1,
            },
            Duration::from_millis(10),
            Duration::from_millis(10),
        )
        .unwrap();

        wait_for(&mut polling, |state| {
            state.status == ConnectionStatus::NoDevice
        });
        assert_eq!(
            polling.snapshot().status.message(),
            Some("No usb2snes device attached")
        );
        assert_eq!(polls.load(Ordering::SeqCst), 0);

        mode.store(1, Ordering::SeqCst);
        wait_for(&mut polling, |state| {
            state.status == ConnectionStatus::Connected
                && state.buttons.iter().next() == Some(Pressed::A)
        });

        mode.store(2, Ordering::SeqCst);
        wait_for(&mut polling, |state| {
            state.status == ConnectionStatus::NoDevice
        });
        assert_eq!(polling.snapshot().buttons.iter().next(), None);
    }

    #[test]
    fn failed_first_read_is_reported_as_read_failure_and_can_recover() {
        struct ReadClient {
            release: Option<mpsc::Receiver<()>>,
            started: mpsc::Sender<()>,
            healthy: Arc<AtomicUsize>,
        }
        impl UsbClient for ReadClient {
            fn connect(&mut self) -> Result<(), ConnectionStatus> {
                Ok(())
            }

            fn poll(&mut self, _: ControllerAddresses) -> Result<ButtonState, ()> {
                if let Some(release) = self.release.take() {
                    self.started.send(()).unwrap();
                    release.recv_timeout(Duration::from_secs(2)).unwrap();
                }
                if self.healthy.load(Ordering::SeqCst) == 1 {
                    Ok(ButtonState::from_le_bytes([0x80, 0]))
                } else {
                    Err(())
                }
            }
        }

        let (release, receiver) = mpsc::channel();
        let (started, ready) = mpsc::channel();
        let healthy = Arc::new(AtomicUsize::new(0));
        let mut polling = UsbPolling::start_with_client(
            ReadClient {
                release: Some(receiver),
                started,
                healthy: Arc::clone(&healthy),
            },
            ControllerAddresses {
                address_low: 0,
                address_high: 1,
            },
            Duration::from_millis(10),
            Duration::from_millis(10),
        )
        .unwrap();
        ready.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(polling.snapshot().status, ConnectionStatus::Connecting);
        release.send(()).unwrap();
        wait_for(&mut polling, |state| {
            state.status == ConnectionStatus::ReadFailed
        });
        assert_eq!(polling.snapshot().buttons.iter().next(), None);

        healthy.store(1, Ordering::SeqCst);
        wait_for(&mut polling, |state| {
            state.status == ConnectionStatus::Connected
                && state.buttons.iter().next() == Some(Pressed::A)
        });
    }

    #[test]
    fn blocked_connection_does_not_block_status_access() {
        struct BlockingClient {
            release: mpsc::Receiver<()>,
            started: mpsc::Sender<()>,
        }
        impl UsbClient for BlockingClient {
            fn connect(&mut self) -> Result<(), ConnectionStatus> {
                let _ = self.started.send(());
                let _ = self.release.recv_timeout(Duration::from_secs(1));
                Err(ConnectionStatus::NoEndpoint)
            }

            fn poll(&mut self, _: ControllerAddresses) -> Result<ButtonState, ()> {
                unreachable!()
            }
        }
        let (release, receiver) = mpsc::channel();
        let (started, ready) = mpsc::channel();
        let mut polling = UsbPolling::start_with_client(
            BlockingClient {
                release: receiver,
                started,
            },
            ControllerAddresses {
                address_low: 0,
                address_high: 1,
            },
            Duration::from_millis(10),
            Duration::from_millis(10),
        )
        .unwrap();
        ready.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(polling.snapshot().status, ConnectionStatus::Connecting);
        release.send(()).unwrap();
        wait_for(&mut polling, |state| {
            state.status == ConnectionStatus::NoEndpoint
        });
    }

    #[test]
    fn layout_changes_reach_the_polling_worker() {
        struct AddressClient(mpsc::Sender<ControllerAddresses>);
        impl UsbClient for AddressClient {
            fn connect(&mut self) -> Result<(), ConnectionStatus> {
                Ok(())
            }

            fn poll(&mut self, addresses: ControllerAddresses) -> Result<ButtonState, ()> {
                self.0.send(addresses).map_err(|_| ())?;
                Ok(ButtonState::default())
            }
        }

        let (sent, received) = mpsc::channel();
        let mut polling = UsbPolling::start_with_client(
            AddressClient(sent),
            ControllerAddresses {
                address_low: 1,
                address_high: 2,
            },
            Duration::from_millis(10),
            Duration::from_millis(10),
        )
        .unwrap();
        assert_eq!(
            received
                .recv_timeout(Duration::from_secs(1))
                .unwrap()
                .address_low,
            1
        );
        polling
            .set_addresses(ControllerAddresses {
                address_low: 10,
                address_high: 11,
            })
            .unwrap();
        loop {
            let addresses = received.recv_timeout(Duration::from_secs(1)).unwrap();
            if addresses.address_low == 10 {
                assert_eq!(addresses.address_high, 11);
                break;
            }
        }
    }

    #[test]
    fn empty_device_list_is_reported_without_reading_controller_memory() {
        use std::net::TcpListener;
        use tungstenite::{accept, Message};

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut socket = accept(stream).unwrap();
            let name: serde_json::Value =
                serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
            assert_eq!(name["Opcode"], "Name");
            let list: serde_json::Value =
                serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
            assert_eq!(list["Opcode"], "DeviceList");
            socket.send(Message::text(r#"{"Results":[]}"#)).unwrap();
            match socket.read() {
                Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed)
                | Err(tungstenite::Error::Protocol(_))
                | Ok(Message::Close(_)) => {}
                other => panic!("unexpected message after empty device list: {other:?}"),
            }
        });
        let mut polling = UsbPolling::start_with_client(
            RusbClient {
                endpoint: USB2SnesEndpoint {
                    address: "127.0.0.1".into(),
                    port,
                },
                client: None,
            },
            ControllerAddresses {
                address_low: 0,
                address_high: 1,
            },
            Duration::from_secs(1),
            Duration::from_millis(10),
        )
        .unwrap();
        wait_for(&mut polling, |state| {
            state.status == ConnectionStatus::NoDevice
        });
        assert_eq!(
            polling.snapshot().status.message(),
            Some("No usb2snes device attached")
        );
        drop(polling);
        server.join().unwrap();
    }

    #[test]
    fn device_protocol_error_is_reported_as_read_failure() {
        use std::net::TcpListener;
        use tungstenite::protocol::{frame::coding::CloseCode, CloseFrame};
        use tungstenite::{accept, Message};

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut socket = accept(stream).unwrap();
            socket.read().unwrap(); // Name
            socket.read().unwrap(); // DeviceList
            socket
                .send(Message::text(r#"{"Results":["RetroArch Localhost"]}"#))
                .unwrap();
            socket.read().unwrap(); // Attach
            socket.read().unwrap(); // GetAddress
            socket
                .send(Message::Close(Some(CloseFrame {
                    code: CloseCode::Normal,
                    reason: "Error in device protocol".into(),
                })))
                .unwrap();
        });
        let mut polling = UsbPolling::start_with_client(
            RusbClient {
                endpoint: USB2SnesEndpoint {
                    address: "127.0.0.1".into(),
                    port,
                },
                client: None,
            },
            ControllerAddresses {
                address_low: 0xf90718,
                address_high: 0xf90719,
            },
            Duration::from_secs(10),
            Duration::from_millis(10),
        )
        .unwrap();
        wait_for(&mut polling, |state| {
            state.status == ConnectionStatus::ReadFailed
        });
        assert_eq!(polling.snapshot().buttons.iter().next(), None);
        drop(polling);
        server.join().unwrap();
    }

    #[test]
    fn silent_server_is_reported_and_reconnected() {
        use std::net::TcpListener;
        use tungstenite::{accept, Message};

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let accept_until_first_read = || {
                let (stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut socket = accept(stream).unwrap();
                socket.read().unwrap(); // Name
                socket.read().unwrap(); // DeviceList
                socket
                    .send(Message::text(r#"{"Results":["SD2SNES"]}"#))
                    .unwrap();
                socket.read().unwrap(); // Attach
                socket.read().unwrap(); // GetAddress
                socket
            };
            // Keep enough sockets open without an answer to get past the stalled worker limit.
            let _silent: Vec<_> = (0..=MAX_STALLED_WORKERS)
                .map(|_| accept_until_first_read())
                .collect();
            let mut healthy = accept_until_first_read();
            while healthy.send(Message::binary(vec![0x80, 0])).is_ok() && healthy.read().is_ok() {}
        });
        let endpoint = USB2SnesEndpoint {
            address: "127.0.0.1".into(),
            port,
        };
        let mut polling = UsbPolling::start_with(
            move || RusbClient {
                endpoint: endpoint.clone(),
                client: None,
            },
            ControllerAddresses {
                address_low: 0,
                address_high: 1,
            },
            Duration::from_millis(10),
            Duration::from_millis(10),
            Duration::from_millis(300),
        )
        .unwrap();

        wait_for(&mut polling, |state| {
            state.status == ConnectionStatus::NotResponding
        });
        wait_for(&mut polling, |state| {
            state.status == ConnectionStatus::Connected
                && state.buttons.iter().next() == Some(Pressed::A)
        });
        drop(polling);
        server.join().unwrap();
    }
}
