// SOURCE: cyclops — 4_Firmware/fake-mount/src/lib.rs, the TeenAstro main board for host test suites
// AUTHOR: engineer
// DATE: 2026-10-15 (TeenAstro 1.6.12, dbf2e36: 2026-10-18, #205; the motors' steps: 2026-10-21, #239)
// STATUS: active

//! A fake TeenAstro mount that is the real one: the firmware of the TeenAstro 1.6.12 main board
//! (`upstream/`, commit `dbf2e36`, unmodified), compiled for the host (`board/`, `build.rs`), runs
//! in a child process on a **virtual clock**, behind a **byte-level serial line** on each of its two
//! ports. A client under test talks to it through a [`Link`], which is `Read + Write` like a serial
//! port, and does not need to know the board is not a board.
//!
//! - **Ports.** [`Port::Shc`] is `Serial1`, the hand-controller port, where Cyclops is plugged
//!   (`7_Docs/contrat-teenastro.md`, H2): a 57 600-baud line, 10 bits per byte. [`Port::Usb`] is
//!   `Serial`, the USB port, where another client sits; its bytes take no line time by default.
//! - **Time.** Nothing moves unless the test or a client moves it: [`Board::advance`],
//!   [`Link::sleep`], or a [`Link`] read that waits for a byte. The board's main loop, its
//!   interrupt timers, its real-time clock and the line all run on this clock. A run is
//!   deterministic: same calls, same bytes, same instants.
//! - **Power.** [`Board::power_on`] runs the firmware's `setup()`, about 3.5 s of virtual time
//!   during which `Serial1` is closed. [`Board::power_off`], [`Board::restart`]; the firmware's own
//!   reboots (`:$!#`, `:S!n#`, …) restart it by themselves. The EEPROM is a file kept between lives;
//!   [`Board::erase_eeprom`] erases it while the board is off. The real-time clock keeps running
//!   while the board is off, or is lost by a power cut ([`RtcAfterPowerCut`]).
//! - **GNSS.** A receiver on the board's GNSS port, absent by default, without a fix, or with a fix
//!   whose UTC the test chooses ([`Board::set_gnss`], [`Gnss`]). It sends NMEA sentences; the
//!   firmware reads them as on the board.
//! - **Interposition.** On each port and in each [`Direction`], the line can be delayed
//!   ([`Board::set_line_delay`]), cut ([`Board::cut_line`]), or tampered with byte by byte
//!   ([`Board::tamper`]: drop, change or add bytes at a position the test chooses). The board's main
//!   loop can be held ([`Board::hold_loop`]) while its interrupts keep running.
//! - **Triggers.** An action aimed at a frame rather than an instant ([`Board::on_passage`]): when
//!   the k-th occurrence of a sequence of bytes has passed the line of a port towards the board, a
//!   frame is written on a port as another client would, the board restarts, its loop is held, or
//!   a line is cut, at that instant, by the harness itself ([`Action`]).
//! - **The motors' steps.** Per [`Axis`], the signed count of the step pulses the firmware sent to
//!   its motor driver, and its changes, each dated on the virtual clock, since the last reading
//!   ([`Board::steps`]): what turns the motor's shaft, not the firmware's `pos`.
//!
//! `README.md` beside this crate documents the interface for the client's tests, what is stubbed,
//! and where the firmware disagrees with `7_Docs/`.

use std::collections::VecDeque;
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// The board program built by `build.rs`; empty when the crate was built for another target.
const BOARD_PROGRAM: &str = env!("CYCLOPS_FAKE_MOUNT_BOARD");

/// Size of the board's EEPROM: a Teensy 3.2's (`board/shim/EEPROM.h`).
pub const EEPROM_SIZE: usize = 2048;

/// A serial port of the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Port {
    /// `Serial1`, the hand-controller port: Cyclops's.
    Shc,
    /// `Serial`, the USB port: another client's.
    Usb,
}

impl Port {
    fn index(self) -> usize {
        match self {
            Port::Usb => 0,
            Port::Shc => 1,
        }
    }
}

/// A direction on a port's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// From the client to the board.
    ToBoard,
    /// From the board to the client.
    FromBoard,
}

impl Direction {
    fn index(self) -> usize {
        match self {
            Direction::ToBoard => 0,
            Direction::FromBoard => 1,
        }
    }
}

/// A byte entering a line, as a tamper function sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passing {
    /// Its rank on this port and direction, from 0, counting every byte that entered it since
    /// the [`Board`] was created, cut or not, tampered or not. [`Board::passed`] gives the next one.
    pub index: u64,
    /// The byte, as its sender wrote it.
    pub byte: u8,
    /// When its sender wrote it.
    pub at: Duration,
}

/// What replaces a byte on the line: nothing (lost), another byte (changed), several (added).
pub type Tamper = Box<dyn FnMut(&Passing) -> Vec<u8> + Send>;

/// What a trigger does when it fires ([`Board::on_passage`]), at the instant the occurrence it
/// waits for has passed the line, the board having run up to that instant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Writes these bytes on the line of this port towards the board, as a client of that port
    /// would at that instant: after what is already on that line. [`Port::Usb`] is "another
    /// client"; its replies reach the port's [`Link`].
    Write(Port, Vec<u8>),
    /// Cuts the power, then powers on again after this long, as [`Board::restart`].
    Restart(Duration),
    /// Holds the main loop this long, as [`Board::hold_loop`]; nothing if the board is off.
    HoldLoop(Duration),
    /// Cuts the line of this port in this direction, as [`Board::cut_line`]; the test restores it.
    CutLine(Port, Direction),
}

/// A trigger armed by [`Board::on_passage`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Trigger(usize);

/// The GNSS receiver on the board's GNSS port (`Serial3`), as [`Board::set_gnss`] sets it. It is
/// not the firmware: the harness simulates it (`board/shim/GnssReceiver.h`), and the firmware reads
/// its NMEA sentences at 9600 bauds, as on the board, only while the mount is at home or parked
/// (`Command_GNSS.cpp:33`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gnss {
    /// No receiver: the port carries nothing. The default.
    Absent,
    /// A receiver that talks, once a second, without a fix: no time, no date, no position.
    NoFix,
    /// A receiver with a fix.
    Fix(GnssFix),
}

/// What a receiver with a fix sends, once a second, at each whole second of its UTC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GnssFix {
    /// Its UTC now, at the call of [`Board::set_gnss`], since the Unix epoch. It runs with virtual
    /// time from there, through the board's power cuts; it need not agree with the board's clock.
    pub utc: Duration,
    /// Latitude, degrees, north positive.
    pub latitude: f64,
    /// Longitude, degrees, **east** positive, as NMEA gives it (TeenAstro's site is west positive).
    pub longitude: f64,
    /// Altitude above the mean sea level, metres.
    pub altitude: f64,
    /// Horizontal dilution of precision.
    pub hdop: f64,
}

/// What the board's real-time clock reads when the board is powered on after a power cut. What
/// the real board does is not in the TeenAstro repository: it depends on the board's backup
/// supply (contract H7, [carte 16]). The firmware's own reboots never touch the clock: the board
/// keeps its power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RtcAfterPowerCut {
    /// The clock kept running while the board was off, as a battery-backed clock does. The
    /// default, the fake mount's assumption until a board says otherwise.
    Kept,
    /// The clock was lost: at power-on it reads this instant, since the Unix epoch, and runs from
    /// there. (A Teensy 3.2 whose clock lost its supply restarts it at the build time of the
    /// firmware, in the Teensyduino core, outside the repository.)
    Lost(Duration),
}

/// A motor of the mount, by the firmware's axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    /// Axis 1: right ascension, or azimuth on an alt-az mount.
    One,
    /// Axis 2: declination, or altitude on an alt-az mount.
    Two,
}

impl Axis {
    fn index(self) -> usize {
        match self {
            Axis::One => 0,
            Axis::Two => 1,
        }
    }
}

/// The largest [`Config::step_history`].
pub const MAX_STEP_HISTORY: usize = 1 << 28;

/// A change of a motor's step count: one step pulse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepChange {
    /// When the pulse rose on the STEP line, in virtual time since the board was created.
    pub at: Duration,
    /// The count after it: the previous count plus or minus one.
    pub count: i64,
}

/// A reading of a motor's steps ([`Board::steps`]).
///
/// The count is of the pulses on the motor's STEP line, each a (micro)step of its driver at the
/// microstepping the board configured (`:GXMM`), signed by its DIR line at the pulse. The sign is
/// the firmware's axis sense with the motor not reversed: with `:SXMR` off, a step towards a
/// growing `pos` (`:GXDP0#`, `:GXDP1#`) is +1; with it on, −1, as the shaft turns. The count
/// starts at 0 when the [`Board`] is created and is kept across power cuts and reboots: the motor
/// stays where it is. It is not `pos`, which the firmware rewrites without a step (a sync, a
/// return home, a change of gear, steps per rotation or microsteps); and the backlash steps move
/// the motor and not `pos`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Steps {
    /// The count now.
    pub count: i64,
    /// The changes since the last reading, oldest first, each at or before now; at most
    /// [`Config::step_history`].
    pub changes: Vec<StepChange>,
    /// How many changes since the last reading were dropped, the oldest ones, for want of room:
    /// 0 when `changes` is the whole history since then.
    pub lost: u64,
}

/// How a [`Board`] is built.
#[derive(Clone, Debug)]
pub struct Config {
    /// The reading of the board's real-time clock at the first power-on, since the Unix epoch.
    pub rtc: Duration,
    /// The period of the firmware's main loop. The real board's is not measured; a frame is
    /// served by the first iteration after its `#` arrives.
    pub loop_period: Duration,
    /// The rate of the hand-controller line, in bauds, 10 bits per byte (8N1). The firmware opens
    /// `Serial1` at 57 600 (`Application.cpp:160-161`); at any other rate of the board's UART
    /// (after `:SBn#`), the port carries nothing.
    pub shc_baud: u32,
    /// How long a byte takes on the USB line.
    pub usb_byte_time: Duration,
    /// How many bytes `Serial1`'s receive buffer holds; a byte that finds it full is lost
    /// (`board/shim/arduino.h`).
    pub shc_rx_capacity: usize,
    /// What the real-time clock reads when the board is powered on after a power cut;
    /// [`Board::set_rtc_after_power_cut`] changes it later.
    pub rtc_after_power_cut: RtcAfterPowerCut,
    /// How many changes of its step count each motor keeps between two readings
    /// ([`Board::steps`]), at least 1 and at most 2²⁸. Beyond, the oldest are dropped, and the
    /// reading says how many ([`Steps::lost`]). A change takes 16 bytes in the board program and
    /// 16 in the harness: 1 MiB on each side per motor at the default, filled only as steps come.
    pub step_history: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            // 2026-10-14T21:00:00Z
            rtc: Duration::from_secs(1_792_011_600),
            loop_period: Duration::from_micros(100),
            shc_baud: 57_600,
            usb_byte_time: Duration::ZERO,
            shc_rx_capacity: 63,
            rtc_after_power_cut: RtcAfterPowerCut::Kept,
            // 16 minutes of sidereal tracking at the default configuration (67 steps a second),
            // a second and a half of a goto at its top rate.
            step_history: 65_536,
        }
    }
}

/// The TeenAstro main board. Cloning gives another handle on the same board.
#[derive(Clone)]
pub struct Board {
    shared: Arc<Mutex<Inner>>,
}

/// One client's end of a port's line. It reads what reached it and writes onto the line, on the
/// board's virtual clock. One link per port: two links on one port share its bytes.
#[derive(Clone)]
pub struct Link {
    shared: Arc<Mutex<Inner>>,
    port: Port,
    read_timeout: Duration,
}

impl Board {
    /// A board, powered off, with an erased EEPROM.
    pub fn new(config: Config) -> io::Result<Board> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        if BOARD_PROGRAM.is_empty() {
            return Err(io::Error::other(
                "the TeenAstro board program was not built: this crate was compiled for another target than the host (build.rs)",
            ));
        }
        let dir = std::env::temp_dir().join(format!(
            "cyclops-fake-mount-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir)?;
        let shc_byte_time = 10_000_000_000 / u64::from(config.shc_baud.max(1));
        let usb_byte_time = nanos(config.usb_byte_time);
        let wires = [
            [Wire::new(usb_byte_time), Wire::new(usb_byte_time)],
            [Wire::new(shc_byte_time), Wire::new(shc_byte_time)],
        ];
        if !(1..=MAX_STEP_HISTORY).contains(&config.step_history) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("step_history must be from 1 to {MAX_STEP_HISTORY}"),
            ));
        }
        let rtc_us = config.rtc.as_secs_f64() * 1e6;
        let motors = [
            StepTrack::new(config.step_history),
            StepTrack::new(config.step_history),
        ];
        Ok(Board {
            shared: Arc::new(Mutex::new(Inner {
                config,
                dir,
                now: 0,
                life: None,
                restart_at: None,
                lives: 0,
                reboots: 0,
                rtc_at: 0,
                rtc_us,
                gnss: Gnss::Absent,
                gnss_at: 0,
                wires,
                rx: [VecDeque::new(), VecDeque::new()],
                power_on_at: None,
                armed: Vec::new(),
                due: Vec::new(),
                fired: Vec::new(),
                motors,
            })),
        })
    }

    /// A board built with `config`, powered on.
    pub fn start(config: Config) -> io::Result<Board> {
        let board = Board::new(config)?;
        board.power_on()?;
        Ok(board)
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        lock(&self.shared)
    }

    /// A client's end of `port`, with a read timeout of one second.
    pub fn link(&self, port: Port) -> Link {
        Link {
            shared: Arc::clone(&self.shared),
            port,
            read_timeout: Duration::from_secs(1),
        }
    }

    /// The virtual time, since the board was created.
    pub fn now(&self) -> Duration {
        Duration::from_nanos(self.inner().now)
    }

    /// Lets `duration` of virtual time pass.
    pub fn advance(&self, duration: Duration) -> io::Result<()> {
        let mut inner = self.inner();
        let target = inner.now + nanos(duration);
        inner.advance_to(target)
    }

    /// Powers the board on now: the firmware's `setup()` runs, then its loop. Does nothing if it
    /// is on, or restarting. After a power cut, the real-time clock reads what
    /// [`Config::rtc_after_power_cut`] says.
    pub fn power_on(&self) -> io::Result<()> {
        let mut inner = self.inner();
        let now = inner.now;
        inner.power_on_at = None;
        inner.power_on(now)
    }

    /// Sets what the real-time clock reads at the next power-ons that follow a power cut.
    pub fn set_rtc_after_power_cut(&self, rtc: RtcAfterPowerCut) {
        self.inner().config.rtc_after_power_cut = rtc;
    }

    /// Sets the GNSS receiver on the board's GNSS port, from now on, whether the board is on or
    /// off: the receiver is not the board, and keeps its state and its clock through the board's
    /// power cuts and reboots. Bytes it already put on the line still arrive.
    pub fn set_gnss(&self, gnss: Gnss) -> io::Result<()> {
        let mut inner = self.inner();
        inner.gnss = gnss;
        inner.gnss_at = inner.now;
        let Some(start) = inner.life.as_ref().map(|life| life.start) else {
            return Ok(());
        };
        let spec = inner.gnss_spec(start);
        let life = inner.life.as_mut().expect("on");
        life.request(&format!("gnss {spec}"))?;
        match life.reply()? {
            Reply::Ok => Ok(()),
            other => Err(life.protocol_error(&format!("unexpected reply to gnss: {other:?}"))),
        }
    }

    /// The GNSS receiver, as last set.
    pub fn gnss(&self) -> Gnss {
        self.inner().gnss
    }

    /// Cuts the power now. What the board had in RAM is lost; its EEPROM and its real-time clock
    /// are kept. Bytes already on a line still arrive.
    pub fn power_off(&self) -> io::Result<()> {
        self.inner().power_off()
    }

    /// Cuts the power for `off`, then powers on again.
    pub fn restart(&self, off: Duration) -> io::Result<()> {
        self.power_off()?;
        self.advance(off)?;
        self.power_on()
    }

    /// Whether the board is on: powered and not in a reboot of its own, nor in the power cut of an
    /// [`Action::Restart`].
    pub fn is_on(&self) -> bool {
        self.inner().life.is_some()
    }

    /// How many times the firmware rebooted the board by itself.
    pub fn reboots(&self) -> u32 {
        self.inner().reboots
    }

    /// Erases the EEPROM (all 0xFF, a new chip). The board must be off.
    pub fn erase_eeprom(&self) -> io::Result<()> {
        let inner = self.inner();
        if inner.life.is_some() || inner.restart_at.is_some() {
            return Err(io::Error::other("the EEPROM is erased with the board off"));
        }
        match fs::remove_file(inner.eeprom_path()) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// The EEPROM's bytes, as the firmware left them at the end of the last step of the clock.
    pub fn eeprom(&self) -> io::Result<Vec<u8>> {
        let inner = self.inner();
        match fs::read(inner.eeprom_path()) {
            Ok(bytes) => Ok(bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![0xFF; EEPROM_SIZE]),
            Err(e) => Err(e),
        }
    }

    /// The reading of the board's real-time clock, since the Unix epoch.
    pub fn rtc(&self) -> io::Result<Duration> {
        let mut inner = self.inner();
        let now = inner.now;
        let us = inner.rtc_us_at(now)?;
        Ok(Duration::from_secs_f64(us / 1e6))
    }

    /// The steps of the motor of `axis`: its count now, and its changes since the last reading of
    /// this axis, which this reading forgets. Board on or off.
    pub fn steps(&self, axis: Axis) -> io::Result<Steps> {
        let mut inner = self.inner();
        inner.take_steps(axis.index())?;
        let now = inner.now;
        Ok(inner.motors[axis.index()].read(now))
    }

    /// Holds the firmware's main loop for `duration` from now: no frame is served, no reply
    /// written, while the interrupts keep running (tracking, the sidereal clock). The board must
    /// be on.
    pub fn hold_loop(&self, duration: Duration) -> io::Result<()> {
        let mut inner = self.inner();
        let until = inner.now + nanos(duration);
        let life = inner
            .life
            .as_mut()
            .ok_or_else(|| io::Error::other("the board is off"))?;
        let board_t = until.saturating_sub(life.start);
        life.request(&format!("hold {board_t}"))?;
        match life.reply()? {
            Reply::Ok => Ok(()),
            other => Err(life.protocol_error(&format!("unexpected reply to hold: {other:?}"))),
        }
    }

    /// Adds `delay` to every byte that enters the line of `port` in `direction` from now on. The
    /// bytes keep their order.
    pub fn set_line_delay(&self, port: Port, direction: Direction, delay: Duration) {
        self.inner().wires[port.index()][direction.index()].delay = nanos(delay);
    }

    /// Cuts (`true`) or restores the line of `port` in `direction`: while it is cut, the bytes
    /// that enter it are lost. Bytes already on it still arrive.
    pub fn cut_line(&self, port: Port, direction: Direction, cut: bool) {
        self.inner().wires[port.index()][direction.index()].cut = cut;
    }

    /// Passes every byte that enters the line of `port` in `direction` through `tamper`, which
    /// returns the bytes that go on in its place; `None` removes it.
    pub fn tamper(&self, port: Port, direction: Direction, tamper: Option<Tamper>) {
        self.inner().wires[port.index()][direction.index()].tamper = tamper;
    }

    /// The rank the next byte entering the line of `port` in `direction` will have
    /// ([`Passing::index`]).
    pub fn passed(&self, port: Port, direction: Direction) -> u64 {
        self.inner().wires[port.index()][direction.index()].count
    }

    /// Arms a trigger: when the `occurrence`-th occurrence (from 1) of `bytes`, counted from now,
    /// has passed the line of `port` towards the board, `action` runs, at that instant.
    ///
    /// - **What passes the line** is what the board receives: the bytes after [`Board::tamper`],
    ///   without those a cut lost, while the board is on. Occurrences may overlap.
    /// - **The instant** is the arrival of the occurrence's last byte. The board has run up to it,
    ///   every event of its own at that instant included (the byte delivered, a loop turn due
    ///   then); the bytes that arrive at the same instant after it reach the board after the
    ///   action.
    /// - **The action is the harness's**, run as the clock reaches the instant, outside any
    ///   tamper function and without a client's call: it is deterministic, as the rest.
    /// - A trigger fires once. A board without a trigger is unchanged by this: the harness
    ///   hands each byte to the board as the clock reaches its arrival, as it always did.
    ///
    /// `bytes` must not be empty, and `occurrence` must be at least 1.
    pub fn on_passage(
        &self,
        port: Port,
        bytes: &[u8],
        occurrence: u32,
        action: Action,
    ) -> io::Result<Trigger> {
        if bytes.is_empty() || occurrence == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a trigger waits for at least one byte, at least once",
            ));
        }
        let mut inner = self.inner();
        let id = inner.fired.len();
        inner.fired.push(None);
        inner.armed.push(Armed {
            id,
            port,
            pattern: bytes.to_vec(),
            window: VecDeque::with_capacity(bytes.len()),
            left: occurrence,
            action,
        });
        Ok(Trigger(id))
    }

    /// The instant `trigger` fired, its action run; `None` while it has not.
    pub fn fired(&self, trigger: Trigger) -> Option<Duration> {
        self.inner()
            .fired
            .get(trigger.0)
            .copied()
            .flatten()
            .map(Duration::from_nanos)
    }

    /// Disarms `trigger` if it has not fired; returns whether it was still armed.
    pub fn disarm(&self, trigger: Trigger) -> bool {
        let mut inner = self.inner();
        let before = inner.armed.len();
        inner.armed.retain(|armed| armed.id != trigger.0);
        before != inner.armed.len()
    }
}

impl Link {
    /// The port this link is plugged into.
    pub fn port(&self) -> Port {
        self.port
    }

    /// How long a read waits, in virtual time, for a first byte.
    pub fn read_timeout(&self) -> Duration {
        self.read_timeout
    }

    /// Sets how long a read waits, in virtual time, for a first byte; at least one nanosecond.
    pub fn set_read_timeout(&mut self, timeout: Duration) {
        self.read_timeout = timeout.max(Duration::from_nanos(1));
    }

    /// The virtual time, since the board was created.
    pub fn now(&self) -> Duration {
        Duration::from_nanos(lock(&self.shared).now)
    }

    /// Lets `duration` of virtual time pass.
    pub fn sleep(&self, duration: Duration) -> io::Result<()> {
        let mut inner = lock(&self.shared);
        let target = inner.now + nanos(duration);
        inner.advance_to(target)
    }

    /// The bytes that reached this end of the line, without waiting.
    pub fn read_now(&mut self) -> Vec<u8> {
        let mut inner = lock(&self.shared);
        let now = inner.now;
        let arrived = &mut inner.wires[self.port.index()][Direction::FromBoard.index()].arrived;
        let mut out = Vec::new();
        while arrived.front().is_some_and(|b| b.arrival <= now) {
            out.extend(arrived.pop_front().map(|b| b.byte));
        }
        out
    }

    /// Writes `frame`, then gathers what comes back until `quiet` passes without a byte. A test
    /// helper for "another client"; it knows nothing of reply forms.
    pub fn exchange(&mut self, frame: &[u8], quiet: Duration) -> io::Result<Vec<u8>> {
        self.write_all(frame)?;
        let saved = self.read_timeout;
        self.set_read_timeout(quiet);
        let mut reply = Vec::new();
        let mut buf = [0u8; 256];
        let result = loop {
            match self.read(&mut buf) {
                Ok(n) => reply.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::TimedOut => break Ok(reply),
                Err(e) => break Err(e),
            }
        };
        self.read_timeout = saved;
        result
    }
}

impl Read for Link {
    /// Returns the bytes that reached this end of the line, waiting in virtual time for the first
    /// one up to the read timeout; after which, an error of kind `TimedOut`.
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut inner = lock(&self.shared);
        let deadline = inner.now + nanos(self.read_timeout);
        loop {
            let now = inner.now;
            let arrived = &mut inner.wires[self.port.index()][Direction::FromBoard.index()].arrived;
            let mut n = 0;
            while n < buf.len() && arrived.front().is_some_and(|b| b.arrival <= now) {
                buf[n] = arrived.pop_front().map_or(0, |b| b.byte);
                n += 1;
            }
            if n > 0 {
                return Ok(n);
            }
            if now >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "no byte before the read timeout",
                ));
            }
            let target = arrived
                .front()
                .map_or(deadline, |b| b.arrival.min(deadline));
            inner.advance(target, true)?;
        }
    }
}

impl Write for Link {
    /// Puts the bytes on the line now, one after the other at the line's rate.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        lock(&self.shared).client_write(self.port, buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Inside
// ---------------------------------------------------------------------------------------------

fn lock(shared: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn nanos(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

struct Inner {
    config: Config,
    /// Holds the EEPROM file and the board's stderr, one file per life.
    dir: PathBuf,
    /// Virtual time, in nanoseconds.
    now: u64,
    life: Option<Life>,
    /// When the firmware rebooted the board: the instant its next life begins.
    restart_at: Option<u64>,
    lives: u32,
    reboots: u32,
    /// The real-time clock read `rtc_us` (microseconds since the Unix epoch) at `rtc_at`.
    rtc_at: u64,
    rtc_us: f64,
    /// The GNSS receiver, set at virtual time `gnss_at` (its fix's UTC is the reading then).
    gnss: Gnss,
    gnss_at: u64,
    /// Per port (USB, SHC), per direction (to the board, from the board).
    wires: [[Wire; 2]; 2],
    /// Per port: the bytes on their way to the board, with their arrival, not yet handed to it.
    /// They are handed over as the clock reaches them, where the triggers watch them pass.
    rx: [VecDeque<(u64, u8)>; 2],
    /// When the power cut of an [`Action::Restart`] ends.
    power_on_at: Option<u64>,
    /// The triggers waiting for their occurrence.
    armed: Vec<Armed>,
    /// The triggers fired, whose action waits for the clock to reach its instant, in time order.
    due: Vec<Due>,
    /// Per trigger, the instant its action ran.
    fired: Vec<Option<u64>>,
    /// Per motor (axis 1, axis 2), its steps.
    motors: [StepTrack; 2],
}

struct Armed {
    id: usize,
    port: Port,
    pattern: Vec<u8>,
    /// The last bytes that passed, at most as many as the pattern has.
    window: VecDeque<u8>,
    /// Occurrences still to pass.
    left: u32,
    action: Action,
}

impl Armed {
    /// Takes a byte that passed the line; true when it completes the awaited occurrence.
    fn passes(&mut self, byte: u8) -> bool {
        if self.window.len() == self.pattern.len() {
            self.window.pop_front();
        }
        self.window.push_back(byte);
        if self.window.len() == self.pattern.len() && self.window.iter().eq(self.pattern.iter()) {
            self.left -= 1;
        }
        self.left == 0
    }
}

struct Due {
    at: u64,
    id: usize,
    action: Action,
}

struct ArrivedByte {
    written: u64,
    arrival: u64,
    byte: u8,
}

struct Wire {
    byte_time: u64,
    free_at: u64,
    last_arrival: u64,
    delay: u64,
    cut: bool,
    tamper: Option<Tamper>,
    count: u64,
    /// From the board only: the bytes on their way to the client, in order of arrival.
    arrived: VecDeque<ArrivedByte>,
}

impl Wire {
    fn new(byte_time: u64) -> Wire {
        Wire {
            byte_time,
            free_at: 0,
            last_arrival: 0,
            delay: 0,
            cut: false,
            tamper: None,
            count: 0,
            arrived: VecDeque::new(),
        }
    }

    /// Puts `bytes`, written at `at`, on the line: returns each byte that goes through with the
    /// instant its last bit arrives.
    fn send(&mut self, at: u64, bytes: &[u8]) -> Vec<(u64, u8)> {
        let mut out = Vec::new();
        for &byte in bytes {
            let passing = Passing {
                index: self.count,
                byte,
                at: Duration::from_nanos(at),
            };
            self.count += 1;
            if self.cut {
                continue;
            }
            let replaced = match self.tamper.as_mut() {
                Some(tamper) => tamper(&passing),
                None => vec![byte],
            };
            for b in replaced {
                let start = at.max(self.free_at);
                let end = start + self.byte_time;
                self.free_at = end;
                let arrival = (end + self.delay).max(self.last_arrival);
                self.last_arrival = arrival;
                out.push((arrival, b));
            }
        }
        out
    }
}

/// A motor's steps on the harness's side, across the board's lives.
///
/// The board program keeps the changes of a life, counted from 0 at its power-on, until the
/// harness takes them ([`Inner::take_steps`]): at a reading, before a power cut, and before the
/// firmware's reboot ends the program. Here they become one count, kept from the board's
/// creation, and wait for the next reading.
///
/// **The count is exact at every instant, the history is bounded.** A change dropped, here or by
/// the board program, still gives its count: the board program hands over the last one it dropped
/// as a gap mark, and a change dropped here sets `count`. That holds only if nothing is dropped
/// that the clock has not reached, or will not have reached when the harness's current step ends:
/// the `safe` instant of [`StepTrack::bound`]. A change taken is at or before it, but for those
/// the board ran ahead of the clock (a reboot's second, `board/shim/sim.h`), which neither side
/// drops. A reading drops down to `capacity` first, so it returns at most `capacity` changes;
/// between readings, the memory holds at most `capacity` entries up to `safe`, plus the changes
/// ahead of the clock.
struct StepTrack {
    capacity: usize,
    /// The count when the board's current life began (0 before the first).
    base: i64,
    /// The count of the current life, from 0, as the board program last gave it.
    life: i64,
    /// The count after the last change read or dropped, or the last gap mark passed.
    count: i64,
    /// The changes taken and not yet read, and the gap marks, in time order.
    kept: VecDeque<Kept>,
    /// The changes dropped since the last reading, here or by the board program.
    lost: u64,
}

/// A change taken from the board program, or a gap mark: the last change it dropped.
struct Kept {
    change: StepChange,
    gap: bool,
}

impl StepTrack {
    fn new(capacity: usize) -> StepTrack {
        StepTrack {
            capacity,
            base: 0,
            life: 0,
            count: 0,
            kept: VecDeque::new(),
            lost: 0,
        }
    }

    /// A change of the current life (`gap`: the last one the board program dropped), at virtual
    /// time `at`, its count in that life `count`.
    fn take(&mut self, at: u64, count: i64, gap: bool) {
        self.kept.push_back(Kept {
            change: StepChange {
                at: Duration::from_nanos(at),
                count: self.base + count,
            },
            gap,
        });
    }

    /// The end of a handover: the board program's count in this life, and how many changes it
    /// dropped. `safe` is an instant the clock has reached, or reaches before anyone reads.
    fn took(&mut self, count: i64, lost: u64, safe: u64) {
        self.life = count;
        self.lost += lost;
        self.bound(Duration::from_nanos(safe));
    }

    /// Drops the oldest entries while more than `capacity` are at or before `safe`.
    fn bound(&mut self, safe: Duration) {
        let reached = self.kept.partition_point(|k| k.change.at <= safe);
        for front in self.kept.drain(..reached.saturating_sub(self.capacity)) {
            self.count = front.change.count;
            if !front.gap {
                self.lost += 1;
            }
        }
    }

    /// The current life ends: the next one counts from 0 where this one stopped.
    fn end_life(&mut self) {
        self.base += self.life;
        self.life = 0;
    }

    /// The count at `now`, and the changes up to it since the last reading.
    fn read(&mut self, now: u64) -> Steps {
        let now = Duration::from_nanos(now);
        self.bound(now);
        let mut changes = Vec::new();
        while let Some(front) = self.kept.front()
            && front.change.at <= now
        {
            let front = self.kept.pop_front().expect("a front");
            self.count = front.change.count;
            if !front.gap {
                changes.push(front.change);
            }
        }
        Steps {
            count: self.count,
            changes,
            lost: std::mem::take(&mut self.lost),
        }
    }
}

#[derive(Debug)]
enum Reply {
    Tx {
        port: usize,
        t: u64,
        bytes: Vec<u8>,
    },
    At(u64),
    Boot(u64),
    Reboot(u64, f64),
    Ok,
    Rtc(f64),
    /// A step of a motor: its axis, the board time, the motor's count in this life after it;
    /// `gap`, the last one the board program dropped.
    Step {
        axis: usize,
        t: u64,
        count: i64,
        gap: bool,
    },
    /// The end of a motor's steps: its axis, its count in this life, the changes the board
    /// program dropped.
    Steps {
        axis: usize,
        count: i64,
        lost: u64,
    },
}

struct Life {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    stderr_path: PathBuf,
    /// Virtual time of power-on: board time 0.
    start: u64,
    /// The board time reached, in nanoseconds since power-on.
    board: u64,
}

impl Life {
    fn request(&mut self, line: &str) -> io::Result<()> {
        writeln!(self.stdin, "{line}")
            .and_then(|()| self.stdin.flush())
            .map_err(|e| self.protocol_error(&format!("cannot write to the board: {e}")))
    }

    fn reply(&mut self) -> io::Result<Reply> {
        let mut line = String::new();
        let n = self
            .stdout
            .read_line(&mut line)
            .map_err(|e| self.protocol_error(&format!("cannot read from the board: {e}")))?;
        if n == 0 {
            return Err(self.protocol_error("the board program ended"));
        }
        parse_reply(line.trim_end())
            .ok_or_else(|| self.protocol_error(&format!("unreadable reply {line:?}")))
    }

    fn protocol_error(&mut self, what: &str) -> io::Error {
        let status = match self.child.try_wait() {
            Ok(Some(status)) => format!(" (board program: {status})"),
            _ => String::new(),
        };
        let stderr = fs::read_to_string(&self.stderr_path).unwrap_or_default();
        let tail: Vec<&str> = stderr.lines().rev().take(20).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        io::Error::other(format!(
            "fake mount: {what}{status}; its stderr ends with:\n{}",
            tail.join("\n")
        ))
    }

    fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn parse_reply(line: &str) -> Option<Reply> {
    let mut words = line.split(' ');
    let verb = words.next()?;
    let mut number = || words.next().and_then(|w| w.parse::<u64>().ok());
    let reply = match verb {
        "tx" => {
            let port = usize::try_from(number()?).ok().filter(|p| *p < 2)?;
            let t = number()?;
            let hex = words.next()?;
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|i| {
                    hex.get(i..i + 2)
                        .and_then(|h| u8::from_str_radix(h, 16).ok())
                })
                .collect::<Option<Vec<u8>>>()?;
            Reply::Tx { port, t, bytes }
        }
        "at" => Reply::At(number()?),
        "boot" => Reply::Boot(number()?),
        "reboot" => {
            let t = number()?;
            let rtc = words.next()?.parse::<f64>().ok()?;
            Reply::Reboot(t, rtc)
        }
        "ok" => Reply::Ok,
        "rtc" => Reply::Rtc(words.next()?.parse::<f64>().ok()?),
        "step" | "gap" => {
            let axis = usize::try_from(number()?).ok().filter(|a| *a < 2)?;
            let t = number()?;
            let count = words.next()?.parse::<i64>().ok()?;
            Reply::Step {
                axis,
                t,
                count,
                gap: verb == "gap",
            }
        }
        "steps" => {
            let axis = usize::try_from(number()?).ok().filter(|a| *a < 2)?;
            let count = words.next()?.parse::<i64>().ok()?;
            let lost = words.next()?.parse::<u64>().ok()?;
            Reply::Steps { axis, count, lost }
        }
        _ => return None,
    };
    if words.next().is_some() {
        return None;
    }
    Some(reply)
}

impl Inner {
    fn eeprom_path(&self) -> PathBuf {
        self.dir.join("eeprom.bin")
    }

    /// The real-time clock at virtual time `at`, in microseconds since the Unix epoch.
    fn rtc_us_at(&mut self, at: u64) -> io::Result<f64> {
        if let Some(life) = self.life.as_mut() {
            life.request("rtc")?;
            let Reply::Rtc(us) = life.reply()? else {
                return Err(life.protocol_error("unexpected reply to rtc"));
            };
            let board_now = life.start + life.board;
            return Ok(us - (board_now as f64 - at as f64) / 1e3);
        }
        Ok(self.rtc_us + (at as f64 - self.rtc_at as f64) / 1e3)
    }

    /// The GNSS receiver as the board program takes it (`board/board.cpp`, `gnss`), for a life
    /// that began at virtual time `start`: its UTC is given at that life's board time 0.
    fn gnss_spec(&self, start: u64) -> String {
        match self.gnss {
            Gnss::Absent => "0 0 0 0 0 0".to_string(),
            Gnss::NoFix => "1 0 0 0 0 0".to_string(),
            Gnss::Fix(fix) => {
                let utc0_us =
                    fix.utc.as_secs_f64() * 1e6 + (start as f64 - self.gnss_at as f64) / 1e3;
                format!(
                    "2 {utc0_us:.3} {} {} {} {}",
                    fix.latitude, fix.longitude, fix.altitude, fix.hdop
                )
            }
        }
    }

    /// Starts a life of the board at virtual time `start`.
    fn spawn(&mut self, start: u64) -> io::Result<()> {
        let rtc_us = self.rtc_us_at(start)?;
        self.lives += 1;
        let stderr_path = self.dir.join(format!("board-{}.stderr", self.lives));
        let stderr = fs::File::create(&stderr_path)?;
        let mut child = Command::new(BOARD_PROGRAM)
            .arg("--eeprom")
            .arg(self.eeprom_path())
            .arg("--rtc-us")
            .arg(format!("{rtc_us:.0}"))
            .arg("--loop-us")
            .arg(format!("{}", self.config.loop_period.as_secs_f64() * 1e6))
            .arg("--shc-rx-capacity")
            .arg(self.config.shc_rx_capacity.to_string())
            .arg("--gnss")
            .arg(self.gnss_spec(start))
            .arg("--step-history")
            .arg(self.config.step_history.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(stderr))
            .spawn()
            .map_err(|e| {
                io::Error::other(format!(
                    "cannot start the board program {BOARD_PROGRAM}: {e}"
                ))
            })?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(io::Error::other("the board program has no pipes"));
        };
        let mut life = Life {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            stderr_path,
            start,
            board: 0,
        };
        loop {
            match life.reply()? {
                Reply::Tx { port, t, bytes } => self.board_wrote(start, port, t, &bytes),
                Reply::Boot(t) => {
                    life.board = t;
                    break;
                }
                other => {
                    return Err(
                        life.protocol_error(&format!("unexpected reply at power-on: {other:?}"))
                    );
                }
            }
        }
        self.life = Some(life);
        Ok(())
    }

    /// Powers the board on at virtual time `at`, unless it is on or in a reboot of its own.
    fn power_on(&mut self, at: u64) -> io::Result<()> {
        if self.life.is_some() || self.restart_at.is_some() {
            return Ok(());
        }
        if let (true, RtcAfterPowerCut::Lost(reading)) =
            (self.lives > 0, self.config.rtc_after_power_cut)
        {
            self.rtc_us = reading.as_secs_f64() * 1e6;
            self.rtc_at = at;
        }
        self.spawn(at)
    }

    fn power_off(&mut self) -> io::Result<()> {
        let now = self.now;
        if self.life.is_some() {
            self.rtc_us = self.rtc_us_at(now)?;
            self.rtc_at = now;
            // What the motors did in this life, before it ends.
            self.take_steps(0)?;
            self.take_steps(1)?;
        }
        if let Some(mut life) = self.life.take() {
            life.kill();
            for motor in &mut self.motors {
                motor.end_life();
            }
        }
        self.restart_at = None;
        self.power_on_at = None;
        // What was on its way to the board never reaches it.
        for rx in &mut self.rx {
            rx.clear();
        }
        // What a board ahead of the clock wrote after now was never written.
        for port in &mut self.wires {
            port[Direction::FromBoard.index()]
                .arrived
                .retain(|b| b.written <= now);
        }
        Ok(())
    }

    /// Takes from the board program, if it is on, the steps of motor `axis` since the last time.
    fn take_steps(&mut self, axis: usize) -> io::Result<()> {
        let Some(life) = self.life.as_mut() else {
            return Ok(());
        };
        life.request(&format!("steps {axis}"))?;
        loop {
            match life.reply()? {
                Reply::Step {
                    axis: a,
                    t,
                    count,
                    gap,
                } if a == axis => {
                    self.motors[axis].take(life.start + t, count, gap);
                }
                Reply::Steps {
                    axis: a,
                    count,
                    lost,
                } if a == axis => {
                    let safe = self.now.max(life.start);
                    self.motors[axis].took(count, lost, safe);
                    return Ok(());
                }
                other => {
                    return Err(
                        life.protocol_error(&format!("unexpected reply to steps: {other:?}"))
                    );
                }
            }
        }
    }

    /// The board wrote `bytes` on `port` at board time `t` of the life begun at `start`.
    fn board_wrote(&mut self, start: u64, port: usize, t: u64, bytes: &[u8]) {
        let written = start + t;
        let wire = &mut self.wires[port][Direction::FromBoard.index()];
        for (arrival, byte) in wire.send(written, bytes) {
            wire.arrived.push_back(ArrivedByte {
                written,
                arrival,
                byte,
            });
        }
    }

    /// Puts `bytes` on the line of `port` towards the board now. They reach the board as the clock
    /// reaches their arrival ([`Inner::feed`]); while the board is off, they go nowhere.
    fn client_write(&mut self, port: Port, bytes: &[u8]) -> io::Result<()> {
        let now = self.now;
        let sent = self.wires[port.index()][Direction::ToBoard.index()].send(now, bytes);
        if self.life.is_some() {
            self.rx[port.index()].extend(sent);
        }
        Ok(())
    }

    /// Hands the board the bytes that arrive up to `upto`, in order of arrival, the USB port's
    /// first at the same instant (as the board serves its ports), and lets the triggers watch
    /// them pass. Stops after a byte that fires a trigger, and returns its arrival: the bytes that
    /// follow wait until the trigger's action has run.
    fn feed(&mut self, upto: u64) -> io::Result<Option<u64>> {
        let Some(life) = self.life.as_mut() else {
            return Ok(None);
        };
        loop {
            let mut next: Option<(usize, u64)> = None;
            for (p, rx) in self.rx.iter().enumerate() {
                if let Some(&(at, _)) = rx.front()
                    && at <= upto
                    && next.is_none_or(|(_, n)| at < n)
                {
                    next = Some((p, at));
                }
            }
            let Some((p, at)) = next else {
                return Ok(None);
            };
            let mut hex = String::new();
            let mut fired = false;
            while let Some(&(arrival, byte)) = self.rx[p].front() {
                if arrival != at {
                    break;
                }
                self.rx[p].pop_front();
                hex.push_str(&format!("{byte:02x}"));
                let mut i = 0;
                while i < self.armed.len() {
                    let armed = &mut self.armed[i];
                    if armed.port.index() == p && armed.passes(byte) {
                        let armed = self.armed.remove(i);
                        let due = Due {
                            at,
                            id: armed.id,
                            action: armed.action,
                        };
                        let k = self.due.partition_point(|d| d.at <= at);
                        self.due.insert(k, due);
                        fired = true;
                    } else {
                        i += 1;
                    }
                }
                if fired {
                    break;
                }
            }
            let board_t = at.saturating_sub(life.start);
            life.request(&format!("rx {p} {board_t} {hex}"))?;
            if fired {
                return Ok(Some(at));
            }
        }
    }

    /// Runs a fired trigger's action, the clock at its instant.
    fn act(&mut self, action: Action) -> io::Result<()> {
        match action {
            Action::Write(port, bytes) => self.client_write(port, &bytes),
            Action::Restart(off) => {
                self.power_off()?;
                self.power_on_at = Some(self.now + nanos(off));
                Ok(())
            }
            Action::HoldLoop(duration) => {
                let until = self.now + nanos(duration);
                let Some(life) = self.life.as_mut() else {
                    return Ok(());
                };
                let board_t = until.saturating_sub(life.start);
                life.request(&format!("hold {board_t}"))?;
                match life.reply()? {
                    Reply::Ok => Ok(()),
                    other => {
                        Err(life.protocol_error(&format!("unexpected reply to hold: {other:?}")))
                    }
                }
            }
            Action::CutLine(port, direction) => {
                self.wires[port.index()][direction.index()].cut = true;
                Ok(())
            }
        }
    }

    /// Moves the clock to `target`, running the board up to it, through its reboots.
    fn advance_to(&mut self, target: u64) -> io::Result<()> {
        self.advance(target, false)
    }

    /// Moves the clock towards `target`, running the board, through its reboots, and the
    /// triggers' actions at their instants. With `stop_on_output`, stops as soon as the board has
    /// written a byte: the clock is then at the instant of the write, so that a read can wait for
    /// its arrival exactly.
    fn advance(&mut self, target: u64, stop_on_output: bool) -> io::Result<()> {
        loop {
            // Up to the next action due, if it comes before the target.
            let horizon = self.due.first().map_or(target, |d| d.at.min(target));
            if let Some(at) = self.restart_at.filter(|at| *at <= horizon) {
                self.restart_at = None;
                self.spawn(at)?;
            }
            if let Some(at) = self.power_on_at.filter(|at| *at <= horizon) {
                self.power_on_at = None;
                self.power_on(at)?;
            }
            let mut step = horizon;
            if let Some(at) = self.feed(step)? {
                step = at;
            }
            if let Some(life) = self.life.as_mut().filter(|l| l.start + l.board < step) {
                let start = life.start;
                let mode = if stop_on_output { " stop" } else { "" };
                life.request(&format!("run {}{mode}", step - start))?;
                let mut wrote = false;
                let mut rebooted = false;
                let mut stopped_at = step;
                while let Some(life) = self.life.as_mut() {
                    match life.reply()? {
                        Reply::Tx { port, t, bytes } => {
                            wrote = true;
                            self.board_wrote(start, port, t, &bytes);
                        }
                        Reply::At(t) => {
                            life.board = t;
                            stopped_at = start + t;
                            break;
                        }
                        // The steps of a life that ends: a reboot follows.
                        Reply::Step {
                            axis,
                            t,
                            count,
                            gap,
                        } => {
                            self.motors[axis].take(start + t, count, gap);
                        }
                        Reply::Steps { axis, count, lost } => {
                            // The clock reaches `step` before anyone reads, or the board's last
                            // instant if that is earlier: a change up to `step` may go.
                            let safe = self.now.max(step);
                            self.motors[axis].took(count, lost, safe);
                        }
                        Reply::Reboot(t, rtc_us) => {
                            let _ = life.child.wait();
                            self.life = None;
                            for motor in &mut self.motors {
                                motor.end_life();
                            }
                            self.reboots += 1;
                            self.rtc_at = start + t;
                            self.rtc_us = rtc_us;
                            self.restart_at = Some(start + t);
                            stopped_at = start + t;
                            rebooted = true;
                            // What was on its way to the board died with it.
                            for rx in &mut self.rx {
                                rx.clear();
                            }
                            break;
                        }
                        other => {
                            return Err(
                                life.protocol_error(&format!("unexpected reply to run: {other:?}"))
                            );
                        }
                    }
                }
                if stop_on_output && wrote {
                    self.now = self.now.max(stopped_at.min(target));
                    return Ok(());
                }
                if rebooted {
                    continue;
                }
            }
            // The board is at `step`, or off: the actions due then run.
            if self.due.first().is_some_and(|d| d.at <= step) {
                self.now = self.now.max(step);
                while self.due.first().is_some_and(|d| d.at <= step) {
                    let due = self.due.remove(0);
                    self.fired[due.id] = Some(due.at);
                    self.act(due.action)?;
                }
                continue;
            }
            if step >= target {
                break;
            }
        }
        self.now = self.now.max(target);
        Ok(())
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(mut life) = self.life.take() {
            life.kill();
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}
