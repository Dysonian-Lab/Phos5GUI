//! LED blink on the PM5 when a scan has found a card.
//!
//! The GUI sets the antenna RGB LED with CMD_PM5_RGB_SET (0x0178, payload
//! `[r, g, b]`): green for 200 ms, then `[0, 0, 0]`, which hands the LED back
//! to the firmware's power indicator, 150 ms of that, and so on, three
//! flashes in all. The last frame is always `[0, 0, 0]`.
//!
//! The blink is a courtesy and never part of the scan: it runs in its own
//! task after the result is decided, skips when the port is busy (a running
//! `proxmark3` owns the link; NG has no multiplexing), and every failure is
//! only logged (`log::debug!` and the session log). It works on USB serial
//! ports and on `tcp:` ports (the BWM answers the same NG frames over Wi-Fi,
//! with a CRC where USB sends the postamble magic; `read_ng_response` takes
//! both).
//!
//! Over `ble:` the GUI has no link of its own and BLE allows one connection at
//! a time, so the blink goes through the client (see `client_ng::blink`): as a
//! single script run in the session that holds the link, or, with no session,
//! as one client process for the whole blink (one connect, not one per frame).
//! It never waits for the link: if the BLE lock is taken, an exchange is
//! running or the session is busy, the blink is skipped and the reason goes to
//! the session log, together with how long a blink took.
//!
//! "Busy" means two things: the per-port lock is taken (a one-shot or
//! streaming client is running), or the interactive session's client has the
//! port open (`ManagedPm5Session::is_active_on`; that session holds the lock
//! only while it spawns).
//!
//! The BWM serves one TCP client at a time and may still hold the connection
//! of the `proxmark3` client that has just finished the scan. Over `tcp:` the
//! blink therefore keeps trying for a bounded time (`TCP_RETRY_WINDOW`) with a
//! growing pause, both for the port lock and for the connection, as long as
//! no flash has been acknowledged yet. USB does not retry.
//!
//! Setting: `$XDG_CONFIG_HOME/phos5gui/card-blink` (`~/.config/phos5gui/
//! card-blink`, on macOS too). The blink is opt-in: it is off without the
//! file, with an empty file and with an unknown word. Only a file whose first
//! word is `on`, `1`, `true`, `yes` or `enabled` turns it on. `#` starts a
//! comment.
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use tokio::time::sleep;

use crate::error::AppError;
use crate::pm5::commands::CMD_PM5_RGB_SET;
use crate::probe::client_ng;
use crate::probe::ng_protocol::{build_ng_frame, port_serial_lock, read_ng_response};
use crate::probe::transport;

/// Colour shown while the card is on the reader.
const BLINK_RGB: [u8; 3] = [0, 255, 0];
/// All zero hands the LED back to the firmware.
const RELEASE_RGB: [u8; 3] = [0, 0, 0];
/// How many green flashes a blink shows.
const FLASHES: u32 = 3;
/// How long each flash stays on.
const FLASH_ON: Duration = Duration::from_millis(200);
/// Pause between two flashes (the LED belongs to the firmware then).
const FLASH_OFF: Duration = Duration::from_millis(150);
/// USB timeout of the exchange, as for the other direct NG commands.
const IO_TIMEOUT: Duration = Duration::from_millis(2000);
/// Timeout of one `tcp:` attempt (scaled up for the network by
/// `open_stream`). Short, so that a BWM that accepts the connection but does
/// not answer yet leaves room for another attempt.
const TCP_ATTEMPT_TIMEOUT: Duration = Duration::from_millis(500);
/// How long a `tcp:` blink keeps trying to get the port and the connection,
/// counted from the scan's end. The last attempt may end a little later.
const TCP_RETRY_WINDOW: Duration = Duration::from_millis(2000);
/// Pause before the first retry; it doubles up to `RETRY_PAUSE_MAX`.
const RETRY_PAUSE_MIN: Duration = Duration::from_millis(100);
const RETRY_PAUSE_MAX: Duration = Duration::from_millis(400);
/// How often a taken port lock is looked at during the retry window.
const LOCK_POLL: Duration = Duration::from_millis(50);
const BAUDRATE: u32 = 115200;
/// Same pause after releasing the port as the other direct NG commands: on
/// Windows a following `proxmark3` spawn fails while the handle is closing.
const RELEASE_PAUSE: Duration = Duration::from_millis(150);

/// NG request frame that sets the LED to `rgb`.
pub fn rgb_frame(rgb: [u8; 3]) -> Vec<u8> {
    build_ng_frame(CMD_PM5_RGB_SET, &rgb)
}

/// Whether the settings file text turns the blink on. Empty text, an unknown
/// word and a missing file all mean off.
pub fn parse_setting(text: &str) -> bool {
    let word = text
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim())
        .find(|line| !line.is_empty())
        .and_then(|line| line.split_whitespace().next())
        .map(str::to_ascii_lowercase);
    matches!(
        word.as_deref(),
        Some("on" | "1" | "true" | "yes" | "enabled")
    )
}

/// Path of the settings file, next to `tcp-ports`, with the same XDG rule.
pub fn setting_file_path(xdg_config_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    transport::tcp_ports_file_path(xdg_config_home, home).map(|p| p.with_file_name("card-blink"))
}

fn enabled_in_config() -> bool {
    setting_file_path(
        std::env::var("XDG_CONFIG_HOME").ok().as_deref(),
        std::env::var("HOME").ok().as_deref(),
    )
    .and_then(|path| std::fs::read_to_string(path).ok())
    .is_some_and(|text| parse_setting(&text))
}

/// The frontend treats a model as a PM5 when it contains "PM5" or
/// "PROXMARK5" (the client reports "Proxmark5"); the backend does the same.
pub fn is_pm5_model(model: &str) -> bool {
    let upper = model.to_ascii_uppercase();
    upper.contains("PM5") || upper.contains("PROXMARK5")
}

/// Whether a blink applies to this device and link: a PM5 on a USB serial,
/// `tcp:` or `ble:` port.
pub fn applies_to(model: &str, port: &str) -> bool {
    is_pm5_model(model) && transport::classify_port(port).is_some()
}

/// All conditions known before the port is tried. A session whose client has
/// the port open rules out a blink on USB and `tcp:`, where the GUI writes on
/// its own stream; over `ble:` such a session is the way to blink, the blink
/// runs inside it.
pub fn should_blink(model: &str, port: &str, session_active: bool, enabled: bool) -> bool {
    enabled
        && applies_to(model, port)
        && (!session_active || transport::is_ble_port(port))
}

/// Why a blink failed, and whether a flash had been acknowledged before.
/// Only a blink that never started is tried again.
#[derive(Debug)]
struct BlinkError {
    error: AppError,
    started: bool,
}

/// Per flash: send green, wait `on`, send the release frame, each with its
/// response; wait `off` between flashes. The release is attempted even when
/// the green exchange failed, so the LED is not left green, and the sequence
/// stops at the first error, which is returned.
fn blink_on<S: Read + Write + ?Sized>(
    stream: &mut S,
    flashes: u32,
    on: Duration,
    off: Duration,
) -> Result<(), BlinkError> {
    let mut exchange = |rgb: [u8; 3]| -> Result<(), AppError> {
        stream
            .write_all(&rgb_frame(rgb))
            .map_err(|e| AppError::CommandFailed(format!("Failed to write CMD_PM5_RGB_SET: {e}")))?;
        let resp = read_ng_response(stream)?;
        if resp.status != 0 {
            return Err(AppError::CommandFailed(format!(
                "CMD_PM5_RGB_SET rejected with status {} reason {}",
                resp.status, resp.reason
            )));
        }
        Ok(())
    };
    let mut started = false;
    let mut failure = None;
    for flash in 0..flashes {
        let shown = exchange(BLINK_RGB);
        let shown_ok = shown.is_ok();
        started |= shown_ok;
        failure = failure.or(shown.err());
        if shown_ok {
            std::thread::sleep(on);
        }
        failure = failure.or(exchange(RELEASE_RGB).err());
        if failure.is_some() {
            break;
        }
        if flash + 1 < flashes {
            std::thread::sleep(off);
        }
    }
    match failure {
        None => Ok(()),
        Some(error) => Err(BlinkError { error, started }),
    }
}

/// Retry window of a blink on `port`: `tcp:` retries, USB does not.
fn retry_window(port: &str) -> Duration {
    if transport::is_network_port(port) {
        TCP_RETRY_WINDOW
    } else {
        Duration::ZERO
    }
}

/// Write a blink failure where a tester can find it: the debug log (shown
/// with `RUST_LOG=debug`) and the session log file.
fn note(text: &str) {
    log::debug!("{text}");
    crate::logging::line(text);
}

/// Open the link and flash, trying again until `deadline` as long as no flash
/// has been acknowledged. The stream is closed before each pause so that a
/// BWM that serves one client at a time can take the next connection.
fn blink_until(port: &str, deadline: Instant) -> Result<(), AppError> {
    let io_timeout = if transport::is_network_port(port) {
        TCP_ATTEMPT_TIMEOUT
    } else {
        IO_TIMEOUT
    };
    let mut pause = RETRY_PAUSE_MIN;
    loop {
        let attempt = transport::open_stream(port, BAUDRATE, io_timeout)
            .map_err(|error| BlinkError {
                error,
                started: false,
            })
            .and_then(|mut stream| blink_on(&mut *stream, FLASHES, FLASH_ON, FLASH_OFF));
        match attempt {
            Err(e) if !e.started && Instant::now() + pause < deadline => {
                note(&format!(
                    "Card blink on {port}: {}; trying again in {} ms",
                    e.error,
                    pause.as_millis()
                ));
                std::thread::sleep(pause);
                pause = (pause * 2).min(RETRY_PAUSE_MAX);
            }
            other => return other.map_err(|e| e.error),
        }
    }
}

/// Blink on `port` if nothing else uses it, waiting up to `window` for the
/// port lock and for the connection. Errors mean "did not (fully) blink".
async fn blink_within(port: &str, window: Duration) -> Result<(), AppError> {
    let deadline = Instant::now() + window;
    let guard = loop {
        match port_serial_lock(port).try_lock_owned() {
            Ok(guard) => break guard,
            Err(_) if Instant::now() < deadline => sleep(LOCK_POLL).await,
            Err(_) => {
                return Err(AppError::CommandFailed("port is busy, no blink".into()));
            }
        }
    };
    let port = port.to_string();
    let result = tokio::task::spawn_blocking(move || blink_until(&port, deadline))
        .await
        .map_err(|e| AppError::CommandFailed(format!("blink task failed: {e}")))?;
    sleep(RELEASE_PAUSE).await;
    drop(guard);
    result
}

/// Timeout of the device's reply to each frame of a `ble:` blink, in the
/// client.
const BLE_FRAME_WAIT: Duration = Duration::from_millis(2000);

/// Blink over `ble:` through the client, once, if nothing else uses the link.
/// There is no retry window: the blink is a courtesy, and waiting for the link
/// would hold up what the user does next. The BLE lock is shared by every
/// `ble:` port and held by every client the GUI starts, so a taken lock means
/// the link is busy.
async fn blink_ble(port: &str) -> Result<(), AppError> {
    let guard = port_serial_lock(port)
        .try_lock_owned()
        .map_err(|_| AppError::CommandFailed("the BLE link is busy, no blink".into()))?;
    let params = client_ng::BlinkParams {
        flashes: FLASHES,
        on: FLASH_ON,
        off: FLASH_OFF,
        wait: BLE_FRAME_WAIT,
    };
    let started = Instant::now();
    let owned = port.to_string();
    let result = tokio::task::spawn_blocking(move || client_ng::blink(&owned, &params))
        .await
        .map_err(|e| AppError::CommandFailed(format!("blink task failed: {e}")))?;
    note(&format!(
        "Card blink on {port} took {} ms ({})",
        started.elapsed().as_millis(),
        if result.is_ok() { "ok" } else { "failed" }
    ));
    sleep(RELEASE_PAUSE).await;
    drop(guard);
    result
}

/// Blink once on `port` if nothing else uses it.
async fn blink(port: &str) -> Result<(), AppError> {
    if transport::is_ble_port(port) {
        return blink_ble(port).await;
    }
    blink_within(port, retry_window(port)).await
}

/// Called when a scan found a card. Returns at once; the blink runs on its
/// own task and cannot change the scan result.
pub fn on_card_found(model: &str, port: &str, session_active: bool) {
    if !should_blink(model, port, session_active, enabled_in_config()) {
        return;
    }
    let port = port.to_string();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = blink(&port).await {
            note(&format!("Card blink on {port} failed or skipped: {e}"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn green_frame_bytes() {
        assert_eq!(
            rgb_frame([0, 255, 0]),
            [0x50, 0x4d, 0x33, 0x61, 0x03, 0x80, 0x78, 0x01, 0x00, 0xff, 0x00, 0xcd, 0x42]
        );
    }

    #[test]
    fn release_frame_bytes() {
        assert_eq!(
            rgb_frame([0, 0, 0]),
            [0x50, 0x4d, 0x33, 0x61, 0x03, 0x80, 0x78, 0x01, 0x00, 0x00, 0x00, 0x32, 0x82]
        );
    }

    #[test]
    fn setting_defaults_to_off_and_reads_on_words() {
        assert!(!parse_setting(""));
        assert!(!parse_setting("off\n"));
        assert!(!parse_setting("# on\n"));
        assert!(!parse_setting("maybe"));
        assert!(!parse_setting("0"));
        assert!(!parse_setting("false"));
        assert!(parse_setting("on\n"));
        assert!(parse_setting("# blink\n  ON  # please\n"));
        assert!(parse_setting("1"));
        assert!(parse_setting("true"));
        assert!(parse_setting("yes"));
        assert!(parse_setting("enabled"));
    }

    #[test]
    fn a_missing_setting_file_means_off() {
        let dir = std::env::temp_dir().join("phos5gui-card-blink-missing-test");
        let path = setting_file_path(dir.to_str(), Some("/nonexistent-home"));
        let read = path.and_then(|p| std::fs::read_to_string(p).ok());
        assert!(!read.is_some_and(|text| parse_setting(&text)));
    }

    #[test]
    fn setting_file_follows_xdg_then_home() {
        assert_eq!(
            setting_file_path(Some("/x/cfg"), Some("/h")),
            Some(PathBuf::from("/x/cfg/phos5gui/card-blink"))
        );
        assert_eq!(
            setting_file_path(Some("rel"), Some("/h")),
            Some(PathBuf::from("/h/.config/phos5gui/card-blink"))
        );
        assert_eq!(setting_file_path(None, None), None);
    }

    #[test]
    fn applies_to_pm5_on_usb_tcp_and_ble() {
        assert!(applies_to("Proxmark5", "/dev/ttyACM0"));
        assert!(applies_to("PM5 RDV", "COM3"));
        assert!(applies_to("Proxmark5", "tcp:192.168.4.1:18888"));
        assert!(!applies_to("Proxmark3 RDV4", "/dev/ttyACM0"));
        assert!(!applies_to("Proxmark3 RDV4", "tcp:192.168.4.1:18888"));
        assert!(!applies_to("Proxmark5", "not a port"));
        assert!(applies_to("Proxmark5", "ble:Proxmark5"));
        assert!(applies_to("PM5 RDV", "ble:Proxmark5"));
        assert!(!applies_to("Proxmark3 RDV4", "ble:Proxmark5"));
    }

    #[test]
    fn ble_blinks_only_when_enabled_with_or_without_a_session() {
        // Without the setting nothing is sent, over any link.
        assert!(!should_blink("Proxmark5", "ble:Proxmark5", false, false));
        assert!(!should_blink("Proxmark5", "ble:Proxmark5", true, false));
        // A session holding the BLE link is how the blink is sent, not a reason to skip.
        assert!(should_blink("Proxmark5", "ble:Proxmark5", false, true));
        assert!(should_blink("Proxmark5", "ble:Proxmark5", true, true));
        assert!(!should_blink("Proxmark3 RDV4", "ble:Proxmark5", false, true));
    }

    #[test]
    fn no_blink_while_a_session_client_has_the_port_open() {
        assert!(should_blink("Proxmark5", "/dev/ttyACM0", false, true));
        assert!(!should_blink("Proxmark5", "/dev/ttyACM0", true, true));
        assert!(!should_blink("Proxmark5", "/dev/ttyACM0", false, false));
        assert!(!should_blink("Proxmark3 RDV4", "/dev/ttyACM0", false, true));
    }

    /// Response to CMD_PM5_RGB_SET over `tcp:`: a real CRC (high byte first)
    /// where USB sends the postamble magic.
    const OK_RESPONSE_WITH_CRC: [u8; 12] = [
        0x50, 0x4d, 0x33, 0x62, 0x00, 0x80, 0x00, 0x00, 0x78, 0x01, 0x77, 0xdc,
    ];

    #[test]
    fn crc_response_is_accepted_like_the_usb_one() {
        let resp = read_ng_response(&mut Cursor::new(OK_RESPONSE_WITH_CRC)).expect("crc frame");
        assert_eq!((resp.status, resp.cmd), (0, CMD_PM5_RGB_SET));
        let resp = read_ng_response(&mut Cursor::new(ok_response())).expect("usb frame");
        assert_eq!((resp.status, resp.cmd), (0, CMD_PM5_RGB_SET));
    }

    /// What a complete blink sends: green and release, once per flash.
    fn full_sequence() -> Vec<u8> {
        [rgb_frame([0, 255, 0]), rgb_frame([0, 0, 0])]
            .concat()
            .repeat(FLASHES as usize)
    }

    /// A free loopback port number (nothing listens on it afterwards).
    fn free_port_number() -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.local_addr().expect("addr").port()
    }

    /// A BWM stand-in on loopback. It drops the first `drop_first`
    /// connections right after accepting them (a BWM that still serves
    /// another client), then answers one connection's requests with the
    /// CRC-style response and returns the bytes it received. With `late`, the
    /// port is not listening for the first 300 ms (connections are refused).
    fn fake_bwm(
        drop_first: usize,
        late: bool,
    ) -> (String, std::thread::JoinHandle<Vec<u8>>) {
        let number = free_port_number();
        let early = if late {
            None
        } else {
            Some(std::net::TcpListener::bind(("127.0.0.1", number)).expect("bind"))
        };
        let port = format!("tcp:127.0.0.1:{number}");
        let handle = std::thread::spawn(move || {
            let listener = early.unwrap_or_else(|| {
                std::thread::sleep(Duration::from_millis(300));
                std::net::TcpListener::bind(("127.0.0.1", number)).expect("late bind")
            });
            for _ in 0..drop_first {
                drop(listener.accept().expect("accept busy"));
            }
            let (mut conn, _) = listener.accept().expect("accept");
            let mut seen = Vec::new();
            for _ in 0..FLASHES * 2 {
                let mut request = [0u8; 13];
                conn.read_exact(&mut request).expect("read request");
                seen.extend_from_slice(&request);
                conn.write_all(&OK_RESPONSE_WITH_CRC).expect("write reply");
            }
            seen
        });
        (port, handle)
    }

    const TEST_WINDOW: Duration = Duration::from_secs(5);

    #[tokio::test]
    async fn blink_over_tcp_sends_the_flashes_then_release() {
        let (port, device) = fake_bwm(0, false);
        blink_within(&port, TEST_WINDOW).await.expect("blink over tcp");
        assert_eq!(device.join().expect("device thread"), full_sequence());
    }

    #[tokio::test]
    async fn blink_over_tcp_retries_when_the_bwm_still_serves_another_client() {
        // The first two connections are accepted and closed at once, like a
        // BWM that has not let go of the scan's client yet.
        let (port, device) = fake_bwm(2, false);
        blink_within(&port, TEST_WINDOW).await.expect("blink after retries");
        assert_eq!(device.join().expect("device thread"), full_sequence());
    }

    #[tokio::test]
    async fn blink_over_tcp_retries_when_the_first_connect_is_refused() {
        let (port, device) = fake_bwm(0, true);
        blink_within(&port, TEST_WINDOW).await.expect("blink after refusal");
        assert_eq!(device.join().expect("device thread"), full_sequence());
    }

    #[tokio::test]
    async fn blink_over_tcp_gives_up_after_the_retry_window() {
        let port = format!("tcp:127.0.0.1:{}", free_port_number());
        let started = Instant::now();
        let err = blink_within(&port, Duration::from_millis(500))
            .await
            .expect_err("nothing listens")
            .to_string();
        assert!(err.contains("Failed to connect to 127.0.0.1"), "{err}");
        let took = started.elapsed();
        assert!(took >= Duration::from_millis(300), "gave up too early: {took:?}");
        assert!(took < Duration::from_secs(3), "gave up too late: {took:?}");
    }

    #[test]
    fn only_tcp_retries() {
        assert_eq!(retry_window("tcp:Proxmark5.local:18888"), TCP_RETRY_WINDOW);
        assert_eq!(retry_window("/dev/ttyACM0"), Duration::ZERO);
        assert_eq!(retry_window("COM3"), Duration::ZERO);
    }

    #[tokio::test]
    async fn blink_leaves_a_busy_port_alone() {
        // Nothing listens here: a connect attempt would fail with another
        // error, so the message proves the lock was checked first.
        let port = "tcp:127.0.0.1:9";
        let _held = port_serial_lock(port).lock_owned().await;
        let err = blink_within(port, Duration::from_millis(100))
            .await
            .expect_err("busy")
            .to_string();
        assert!(err.contains("busy"), "{err}");
    }

    #[tokio::test]
    async fn blink_waits_for_a_port_lock_that_is_released_in_time() {
        let (port, device) = fake_bwm(0, false);
        let held = port_serial_lock(&port).lock_owned().await;
        tokio::spawn(async move {
            sleep(Duration::from_millis(200)).await;
            drop(held);
        });
        blink_within(&port, TEST_WINDOW).await.expect("blink after the lock");
        assert_eq!(device.join().expect("device thread"), full_sequence());
    }

    /// Reader and writer in one, like a link to a device.
    struct Link {
        reply: Cursor<Vec<u8>>,
        sent: Vec<u8>,
    }
    impl Read for Link {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.reply.read(buf)
        }
    }
    impl Write for Link {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.sent.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn ok_response() -> Vec<u8> {
        // Header of a status-0 reply to 0x0178 without payload; the firmware
        // answers USB frames with the postamble magic "b3" instead of a CRC.
        let mut frame = Vec::new();
        frame.extend_from_slice(b"PM3b");
        frame.extend_from_slice(&0x8000u16.to_le_bytes());
        frame.extend_from_slice(&[0, 0]);
        frame.extend_from_slice(&CMD_PM5_RGB_SET.to_le_bytes());
        frame.extend_from_slice(b"b3");
        frame
    }

    #[test]
    fn blink_flashes_green_three_times_and_ends_with_the_release() {
        let mut link = Link {
            reply: Cursor::new(vec![ok_response(); 2 * FLASHES as usize].concat()),
            sent: Vec::new(),
        };
        blink_on(&mut link, FLASHES, Duration::ZERO, Duration::ZERO).expect("blink");
        assert_eq!(FLASHES, 3);
        assert_eq!(link.sent, full_sequence());
        assert!(link.sent.ends_with(&rgb_frame([0, 0, 0])));
    }

    #[test]
    fn the_flash_timing_is_clearly_visible() {
        assert_eq!(FLASH_ON, Duration::from_millis(200));
        assert_eq!(FLASH_OFF, Duration::from_millis(150));
    }

    #[test]
    fn blink_still_releases_when_the_first_reply_fails() {
        let mut link = Link {
            reply: Cursor::new(Vec::new()),
            sent: Vec::new(),
        };
        let err = blink_on(&mut link, FLASHES, Duration::ZERO, Duration::ZERO)
            .expect_err("no reply");
        assert!(!err.started, "nothing was acknowledged, so a retry is fine");
        assert_eq!(
            link.sent,
            [rgb_frame([0, 255, 0]), rgb_frame([0, 0, 0])].concat()
        );
    }

    #[test]
    fn a_blink_that_has_started_is_not_repeated() {
        // Green is acknowledged, then the link dies: the release was sent and
        // no further flash follows.
        let mut link = Link {
            reply: Cursor::new(ok_response()),
            sent: Vec::new(),
        };
        let err = blink_on(&mut link, FLASHES, Duration::ZERO, Duration::ZERO)
            .expect_err("link died");
        assert!(err.started);
        assert_eq!(
            link.sent,
            [rgb_frame([0, 255, 0]), rgb_frame([0, 0, 0])].concat()
        );
    }
}
