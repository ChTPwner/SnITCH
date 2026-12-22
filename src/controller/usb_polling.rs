use crate::controller::button_state::ButtonState;
use crate::controller::controller_addresses::ControllerAddresses;
use rusb2snes::{SyncClient, USB2SnesEndpoint};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

const RETRY_DELAY: Duration = Duration::from_secs(1);
const POLL_DELAY: Duration = Duration::from_millis(16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionStatus {
    Connecting,
    NoEndpoint,
    NoDevice,
    Connected,
    PollingStopped,
}

impl ConnectionStatus {
    pub fn message(self) -> Option<&'static str> {
        match self {
            Self::Connecting => Some("Connecting to usb2snes..."),
            Self::NoEndpoint => Some("Not connected to usb2snes websocket"),
            Self::NoDevice => Some("No usb2snes device attached"),
            Self::Connected => None,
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
        log::info!("Attached to {}", device);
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

pub struct UsbPolling {
    commands: mpsc::Sender<Command>,
    snapshot: Arc<Mutex<PollSnapshot>>,
    worker: thread::JoinHandle<()>,
}

impl UsbPolling {
    pub fn start(
        endpoint: USB2SnesEndpoint,
        addresses: ControllerAddresses,
    ) -> std::io::Result<Self> {
        Self::start_with_client(
            RusbClient {
                endpoint,
                client: None,
            },
            addresses,
            RETRY_DELAY,
            POLL_DELAY,
        )
    }

    fn start_with_client(
        mut client: impl UsbClient + Send + 'static,
        mut addresses: ControllerAddresses,
        retry_delay: Duration,
        poll_delay: Duration,
    ) -> std::io::Result<Self> {
        let (commands, receiver) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(PollSnapshot {
            buttons: ButtonState::default(),
            status: ConnectionStatus::Connecting,
        }));
        let worker_snapshot = Arc::clone(&snapshot);
        let worker = thread::Builder::new()
            .name("usb-polling".into())
            .spawn(move || {
                let mut connected = false;
                loop {
                    let (buttons, status, delay) = if connected {
                        match client.poll(addresses) {
                            Ok(buttons) => (buttons, ConnectionStatus::Connected, poll_delay),
                            Err(()) => {
                                connected = false;
                                (
                                    ButtonState::default(),
                                    ConnectionStatus::NoEndpoint,
                                    retry_delay,
                                )
                            }
                        }
                    } else {
                        match client.connect() {
                            Ok(()) => {
                                connected = true;
                                (
                                    ButtonState::default(),
                                    ConnectionStatus::Connected,
                                    Duration::ZERO,
                                )
                            }
                            Err(status) => (ButtonState::default(), status, retry_delay),
                        }
                    };
                    *worker_snapshot.lock().expect("USB snapshot lock poisoned") =
                        PollSnapshot { buttons, status };
                    match receiver.recv_timeout(delay) {
                        Ok(Command::SetAddresses(new_addresses)) => {
                            addresses = new_addresses;
                            worker_snapshot
                                .lock()
                                .expect("USB snapshot lock poisoned")
                                .buttons = ButtonState::default();
                        }
                        Ok(Command::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                }
            })?;
        Ok(Self {
            commands,
            snapshot,
            worker,
        })
    }

    pub fn set_addresses(&self, addresses: ControllerAddresses) -> Result<(), &'static str> {
        self.commands
            .send(Command::SetAddresses(addresses))
            .map_err(|_| "USB polling stopped unexpectedly")
    }

    pub fn snapshot(&self) -> PollSnapshot {
        if self.worker.is_finished() {
            return PollSnapshot {
                buttons: ButtonState::default(),
                status: ConnectionStatus::PollingStopped,
            };
        }
        *self.snapshot.lock().expect("USB snapshot lock poisoned")
    }
}

impl Drop for UsbPolling {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::pressed::Pressed;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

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

    fn wait_for(polling: &UsbPolling, predicate: impl Fn(PollSnapshot) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !predicate(polling.snapshot()) {
            assert!(Instant::now() < deadline, "timed out waiting for USB state");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn no_device_is_visible_and_worker_recovers_after_connection_and_disconnection() {
        let mode = Arc::new(AtomicUsize::new(0));
        let polls = Arc::new(AtomicUsize::new(0));
        let polling = UsbPolling::start_with_client(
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

        wait_for(&polling, |state| state.status == ConnectionStatus::NoDevice);
        assert_eq!(
            polling.snapshot().status.message(),
            Some("No usb2snes device attached")
        );
        assert_eq!(polls.load(Ordering::SeqCst), 0);

        mode.store(1, Ordering::SeqCst);
        wait_for(&polling, |state| {
            state.status == ConnectionStatus::Connected
                && state.buttons.iter().next() == Some(Pressed::A)
        });

        mode.store(2, Ordering::SeqCst);
        wait_for(&polling, |state| state.status == ConnectionStatus::NoDevice);
        assert_eq!(polling.snapshot().buttons.iter().next(), None);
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
        let polling = UsbPolling::start_with_client(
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
        wait_for(&polling, |state| {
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
        let polling = UsbPolling::start_with_client(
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
        let polling = UsbPolling::start_with_client(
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
        wait_for(&polling, |state| state.status == ConnectionStatus::NoDevice);
        assert_eq!(
            polling.snapshot().status.message(),
            Some("No usb2snes device attached")
        );
        drop(polling);
        server.join().unwrap();
    }
}
