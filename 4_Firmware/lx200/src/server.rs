// SOURCE: cyclops — 4_Firmware/lx200/src/server.rs, the LX200 server of the apps
// AUTHOR: engineer
// DATE: 2026-10-17
// STATUS: active

//! The LX200 server the daemon serves to the apps (E8 § 5.2, with the decisions of #131): it
//! answers from the daemon's state — a [`Mount`] — and passes nothing to a board.
//!
//! One [`Server`] holds what the connections share: the [`Mount`], the last right ascension and
//! declination posed by anyone, the held target. Each connection is a [`Session`]: its frame
//! reader, its precision (`:U#`, high at the start), its client and epoch, the target it posed.
//! [`Session::input`] is the whole protocol, without sockets; [`serve`] puts sessions on TCP
//! listeners, on a tokio runtime on one thread (`current_thread`; tokio is the LX200 server's loop,
//! Q7 of the workshop's `plans/architecture-processus.md`), with no timeout of inactivity.
//!
//! **The epoch of a client** (E8 § 4.5, H3): Stellarium is served and read in J2000, the others
//! in JNow (`astro`: the mean equinox of the date, at the system's time when the reply is made).
//! The client is recognised by its first sign, provisional until the trial E-3 says what each app
//! sends: a lone `#` before its first frame is Stellarium's (its « silly byte »); an ACK is INDI's
//! `lx200generic`; anything else is another client. The journal keeps the bytes, the sign taken
//! and the signs seen later, to make the recognition reliable.
//!
//! **The target** (E8 § 6 point 4, retained by #131, provisional until the capture): `:Sr`/`:Sd`
//! pose the target of the connection, and each is also the last right ascension or declination
//! posed by anyone. A `:MS#` (or a `:CM#`) takes the connection's own, and for a part it has not
//! posed, the last posed by anyone — which covers one connection per frame (S14). Once a `:MS#` is
//! accepted, that target becomes **the held target**, one for the whole server, kept in J2000.

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::astro::{self, Equatorial};
use crate::codec;
use crate::frame::{Event, FrameReader, MAX_FRAME};
use crate::journal::{self, Journal};
use crate::mount::{Direction, GotoRefusal, Motion, Mount, Now, Rate, SyncReport};

/// The ports the apps connect to (spec, § Décisions techniques; E8 § 6 point 2).
pub const APP_PORTS: [u16; 2] = [4030, 9999];

/// `:GVP#`.
pub const PRODUCT: &str = "Cyclops";
/// `:GVD#`, in the form of TeenAstro's (`__DATE__`): this version's date.
pub const VERSION_DATE: &str = "Oct 17 2026";
/// `:GT#`: the sidereal rate in Hz × 1 (TeenAstro's value, `dtostrf(f, 0, 5)`), fixed.
pub const TRACKING_RATE: &str = "60.16427";
/// `:SC` answered as Meade documents it (`IN/lx200driver.cpp:1108-1136`: a `1`, "Updating
/// Planetary Data#", then 24 blanks and a `#`, which INDI reads as a second string).
pub const SC_MEADE: &[u8] = b"1Updating Planetary Data#                        #";

/// The date before which the system's clock is taken as not set (the Pi has no clock: it boots in
/// 1970 until NTP has passed).
pub const CLOCK_FLOOR: (i64, u32, u32) = (2026, 10, 1);

/// How `:SC…#` is answered, chosen at launch (E8 § 6 point 1, open until the capture).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScReply {
    /// `1` alone: TeenAstro's (`MU/Command_S.cpp:62-74`).
    One,
    /// [`SC_MEADE`]: the full Meade reply INDI expects.
    Meade,
}

impl ScReply {
    pub fn bytes(self) -> &'static [u8] {
        match self {
            ScReply::One => b"1",
            ScReply::Meade => SC_MEADE,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ScReply::One => "one",
            ScReply::Meade => "meade",
        }
    }
}

/// The system's clock, or a test's.
pub trait Clock: Send + Sync {
    /// Now, as a Unix time (UTC).
    fn unix_now(&self) -> f64;
}

/// The system's clock (NTP in the image).
pub struct SystemClock;

impl Clock for SystemClock {
    fn unix_now(&self) -> f64 {
        journal::system_unix_now()
    }
}

/// Whether a Unix time is before [`CLOCK_FLOOR`]: the clock not set.
pub fn clock_unset(unix: f64) -> bool {
    let (y, m, d) = CLOCK_FLOOR;
    unix < (astro::days_from_civil(y, m, d) * 86_400) as f64
}

/// The epoch of a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Epoch {
    J2000,
    /// The mean equinox of the date.
    JNow,
}

impl Epoch {
    pub fn name(self) -> &'static str {
        match self {
            Epoch::J2000 => "J2000",
            Epoch::JNow => "JNow",
        }
    }
}

/// A client, as recognised by its first sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Client {
    /// A lone `#` before its first frame.
    Stellarium,
    /// An ACK before its first frame: INDI's `lx200generic`.
    Ack,
    /// Neither.
    Other,
}

impl Client {
    pub fn epoch(self) -> Epoch {
        match self {
            Client::Stellarium => Epoch::J2000,
            Client::Ack | Client::Other => Epoch::JNow,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Client::Stellarium => "stellarium",
            Client::Ack => "ack",
            Client::Other => "other",
        }
    }
}

/// A right ascension or a declination posed by a connection, in degrees, in that connection's
/// epoch.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    deg: f64,
    epoch: Epoch,
    conn: u64,
}

/// What the connections share.
struct Shared {
    mount: Box<dyn Mount>,
    last_ra: Option<Part>,
    last_dec: Option<Part>,
    held: Option<Equatorial>,
}

/// The server's configuration, beyond its [`Mount`] and its clock.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub sc_reply: ScReply,
}

/// The server: the shared state, the journal, the clock.
pub struct Server {
    shared: Mutex<Shared>,
    journal: Journal,
    clock: Arc<dyn Clock>,
    config: Config,
    next_conn: AtomicU64,
}

impl Server {
    pub fn new(
        mount: Box<dyn Mount>,
        clock: Arc<dyn Clock>,
        journal: Journal,
        config: Config,
    ) -> Arc<Server> {
        let unix = clock.unix_now();
        journal.program(&format!(
            "cyclops-lx200 {} — {}; mount type {} (ACK '{}'); :SC answered {} ({}); clock {} ({})",
            env!("CARGO_PKG_VERSION"),
            mount.describe(),
            mount.mount_type().name(),
            char::from(mount.mount_type().letter()),
            config.sc_reply.name(),
            journal::escape(config.sc_reply.bytes()),
            journal::iso8601(unix),
            if clock_unset(unix) {
                "NOT SET: check `date`, NTP"
            } else {
                "set"
            },
        ));
        Arc::new(Server {
            shared: Mutex::new(Shared {
                mount,
                last_ra: None,
                last_dec: None,
                held: None,
            }),
            journal,
            clock,
            config,
            next_conn: AtomicU64::new(1),
        })
    }

    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    /// The held target, J2000, if a goto was accepted.
    pub fn held_target(&self) -> Option<Equatorial> {
        self.lock().held
    }

    /// A new connection's number.
    pub fn next_conn(&self) -> u64 {
        self.next_conn.fetch_add(1, Ordering::Relaxed)
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn now(&self) -> Now {
        Now {
            instant: Instant::now(),
            unix: self.clock.unix_now(),
        }
    }
}

/// One connection.
pub struct Session {
    server: Arc<Server>,
    port: u16,
    conn: u64,
    reader: FrameReader,
    high_precision: bool,
    client: Option<Client>,
    ra: Option<Part>,
    dec: Option<Part>,
    late_hash: bool,
    late_ack: bool,
    told_no_position: bool,
}

fn fmt_eq(eq: Equatorial) -> String {
    format!("RA {:.6}° Dec {:+.6}°", eq.ra_deg, eq.dec_deg)
}

impl Session {
    pub fn new(server: Arc<Server>, port: u16, conn: u64) -> Session {
        Session {
            server,
            port,
            conn,
            reader: FrameReader::new(),
            high_precision: true,
            client: None,
            ra: None,
            dec: None,
            late_hash: false,
            late_ack: false,
            told_no_position: false,
        }
    }

    fn note(&self, text: &str) {
        self.server.journal.note(self.port, self.conn, text);
    }

    fn epoch(&self) -> Epoch {
        self.client.map_or(Epoch::JNow, Client::epoch)
    }

    fn recognise(&mut self, client: Client, sign: &str) {
        self.client = Some(client);
        self.note(&format!(
            "client {}: {sign} (provisional sign, E8 § 4.5): served and read in {}",
            client.name(),
            client.epoch().name()
        ));
    }

    /// Reads bytes from the client; returns the replies, in order, each one write.
    pub fn input(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut replies = Vec::new();
        for event in self.reader.read(bytes) {
            match event {
                Event::LoneHash => match self.client {
                    None => self.recognise(Client::Stellarium, "a lone '#' before its first frame"),
                    Some(Client::Stellarium) => {}
                    Some(c) if !self.late_hash => {
                        self.late_hash = true;
                        self.note(&format!(
                            "sign after recognition: a lone '#' on a connection recognised as {} (kept {})",
                            c.name(),
                            c.epoch().name()
                        ));
                    }
                    Some(_) => {}
                },
                Event::Ack => {
                    match self.client {
                        None => self.recognise(
                            Client::Ack,
                            "an ACK (0x06) before its first frame, as INDI's lx200generic opens",
                        ),
                        Some(Client::Ack) => {}
                        Some(c) if !self.late_ack => {
                            self.late_ack = true;
                            self.note(&format!(
                                "sign after recognition: an ACK on a connection recognised as {} (kept {})",
                                c.name(),
                                c.epoch().name()
                            ));
                        }
                        Some(_) => {}
                    }
                    // The board's letter for the `Mount`'s type (`MountType::letter`).
                    replies.push(vec![self.server.lock().mount.mount_type().letter()]);
                }
                Event::Frame(content) => {
                    if self.client.is_none() {
                        let sign = format!(
                            "no sign before its first frame, :{}#",
                            journal::escape(&content)
                        );
                        self.recognise(Client::Other, &sign);
                    }
                    if let Some(reply) = self.command(&content) {
                        replies.push(reply);
                    }
                }
                Event::TooLong => self.note(&format!(
                    "a frame longer than {MAX_FRAME} bytes, dropped without reply"
                )),
                Event::Skipped(_) => {}
            }
        }
        replies
    }

    /// The position served now, J2000, and 0/0 (said once) when the mount has none.
    fn position(&mut self, shared: &mut Shared, now: Now) -> Option<Equatorial> {
        let p = shared.mount.position(now);
        if p.is_none() && !self.told_no_position {
            self.told_no_position = true;
            self.note("no position to serve yet: 00:00:00 +00*00:00 served");
        }
        p
    }

    fn clock_check(&self, now: Now) {
        if clock_unset(now.unix) {
            self.note(&format!(
                "clock not set (system time {}): the J2000/JNow conversion is made at a wrong date; check `date` (NTP)",
                journal::iso8601(now.unix)
            ));
        }
    }

    /// A J2000 position in this client's epoch.
    fn to_client(&self, eq: Equatorial, now: Now) -> Equatorial {
        match self.epoch() {
            Epoch::J2000 => eq,
            Epoch::JNow => {
                self.clock_check(now);
                astro::j2000_to_date(eq, astro::julian_date(now.unix))
            }
        }
    }

    /// A position in `epoch`, in J2000.
    fn to_j2000(&self, eq: Equatorial, epoch: Epoch, now: Now) -> Equatorial {
        match epoch {
            Epoch::J2000 => eq,
            Epoch::JNow => {
                self.clock_check(now);
                astro::date_to_j2000(eq, astro::julian_date(now.unix))
            }
        }
    }

    /// The target a `:MS#` or a `:CM#` of this connection takes, J2000, with where it comes from;
    /// `None` when a part was posed by nobody.
    fn target(&self, shared: &Shared, now: Now) -> Option<(Equatorial, String)> {
        let ra = self.ra.or(shared.last_ra)?;
        let dec = self.dec.or(shared.last_dec)?;
        let mut from = format!(
            "RA posed by c{} in {}, Dec by c{} in {}",
            ra.conn,
            ra.epoch.name(),
            dec.conn,
            dec.epoch.name()
        );
        if self.ra.is_none() || self.dec.is_none() {
            from.push_str(" (this connection's own parts, the others the last posed by anyone)");
        }
        if ra.epoch != dec.epoch {
            from.push_str(&format!(
                "; epochs differ: both read in {}",
                ra.epoch.name()
            ));
        }
        let eq = Equatorial::new(ra.deg, dec.deg);
        Some((self.to_j2000(eq, ra.epoch, now), from))
    }

    /// The target `:Gr#`/`:Gd#` serve, in this client's epoch: the one a `:MS#` would take; each
    /// part posed in this client's epoch is served back as posed, with no conversion (as the board
    /// serves its target back, one part at a time); a part missing, the held target's, else 0.
    fn target_served(&self, shared: &Shared, now: Now) -> Equatorial {
        let own_epoch = self.epoch();
        let (ra, dec) = (self.ra.or(shared.last_ra), self.dec.or(shared.last_dec));
        if let (Some(r), Some(d)) = (ra, dec)
            && (r.epoch != own_epoch || d.epoch != own_epoch)
            && let Some((t, _)) = self.target(shared, now)
        {
            return self.to_client(t, now);
        }
        let fallback = shared
            .held
            .map_or(Equatorial::new(0.0, 0.0), |h| self.to_client(h, now));
        let own = |p: Option<Part>| p.filter(|p| p.epoch == own_epoch).map(|p| p.deg);
        Equatorial {
            ra_deg: own(ra).unwrap_or(fallback.ra_deg),
            dec_deg: own(dec).unwrap_or(fallback.dec_deg),
        }
    }

    fn pose(&mut self, shared: &mut Shared, is_ra: bool, deg: f64) {
        let part = Part {
            deg,
            epoch: self.epoch(),
            conn: self.conn,
        };
        if is_ra {
            self.ra = Some(part);
            shared.last_ra = Some(part);
        } else {
            self.dec = Some(part);
            shared.last_dec = Some(part);
        }
    }

    fn command(&mut self, cmd: &[u8]) -> Option<Vec<u8>> {
        let server = Arc::clone(&self.server);
        let mut guard = server.lock();
        let shared = &mut *guard;
        let now = server.now();
        let hp = self.high_precision;
        let line = |s: String| Some(format!("{s}#").into_bytes());
        match cmd {
            b"GR" => {
                let p = self
                    .position(shared, now)
                    .map_or(Equatorial::new(0.0, 0.0), |p| self.to_client(p, now));
                line(codec::double_to_hms(p.ra_deg / 15.0, hp))
            }
            b"GD" => {
                let p = self
                    .position(shared, now)
                    .map_or(Equatorial::new(0.0, 0.0), |p| self.to_client(p, now));
                line(codec::double_to_dms(p.dec_deg, false, true, hp))
            }
            b"U" => {
                self.high_precision = !self.high_precision;
                self.note(&format!(
                    "precision of this connection: {}",
                    if self.high_precision { "high" } else { "low" }
                ));
                None
            }
            [b'S', b'r', rest @ ..] => {
                let value =
                    codec::hms_to_double(rest, true).or_else(|| codec::hms_to_double(rest, false));
                Some(match value {
                    Some(hours) => {
                        let deg = hours * 15.0;
                        self.pose(shared, true, deg);
                        self.note(&format!(
                            "target RA {deg:.6}° ({}) posed",
                            self.epoch().name()
                        ));
                        b"1".to_vec()
                    }
                    None => b"0".to_vec(),
                })
            }
            [b'S', b'd', rest @ ..] => {
                let value = codec::dms_to_double(rest, true, true).or_else(|| {
                    let trimmed = rest.iter().skip_while(|&&b| b == b' ').count();
                    if !hp || trimmed == 6 {
                        codec::dms_to_double(rest, true, false)
                    } else {
                        None
                    }
                });
                Some(match value {
                    Some(deg) => {
                        self.pose(shared, false, deg);
                        self.note(&format!(
                            "target Dec {deg:+.6}° ({}) posed",
                            self.epoch().name()
                        ));
                        b"1".to_vec()
                    }
                    None => b"0".to_vec(),
                })
            }
            b"MS" => Some(self.goto(shared, now)),
            b"CM" => {
                self.sync(shared, now);
                Some(b"N/A#".to_vec())
            }
            b"D" => Some(if shared.mount.slewing(now) {
                b"\x7f#".to_vec()
            } else {
                b"#".to_vec()
            }),
            b"Q" => {
                let was = shared.mount.abort(now);
                self.note(if was {
                    "stop (:Q#): the goto under way abandoned"
                } else {
                    "stop (:Q#): no goto under way, nothing undone"
                });
                None
            }
            [b'Q', d] | [b'M', d] if matches!(d, b'n' | b's' | b'e' | b'w') => {
                let direction = match d {
                    b'n' => Direction::North,
                    b's' => Direction::South,
                    b'e' => Direction::East,
                    _ => Direction::West,
                };
                let motion = if cmd[0] == b'M' {
                    Motion::Start(direction)
                } else {
                    Motion::Stop(direction)
                };
                shared.mount.motion(motion, now);
                self.note(&format!("arrows: {motion:?}"));
                None
            }
            [b'R', r] if matches!(r, b'G' | b'C' | b'M' | b'S' | b'0'..=b'4') => {
                let rate = match r {
                    b'G' => Rate::Guide,
                    b'C' => Rate::Centre,
                    b'M' => Rate::Find,
                    b'S' => Rate::Max,
                    digit => Rate::Index(digit - b'0'),
                };
                shared.mount.motion(Motion::Rate(rate), now);
                self.note(&format!("arrows' speed: {rate:?}"));
                None
            }
            b"Gc" => line("24".into()),
            b"GM" => line(PRODUCT.into()),
            b"GT" => line(TRACKING_RATE.into()),
            b"Gt" | b"Gtf" => line(codec::double_to_dms(
                shared.mount.site().latitude_deg,
                false,
                true,
                cmd.len() == 3,
            )),
            b"Gg" | b"Ggf" => line(codec::double_to_dms(
                // Meade's convention, positive west, as INDI reads it (`IN/lx200driver.cpp:621`).
                -shared.mount.site().longitude_east_deg,
                true,
                true,
                cmd.len() == 3,
            )),
            b"GG" => line("+00.0".into()),
            b"GL" => line(codec::double_to_hms(
                astro::civil_from_unix(now.unix).hours,
                true,
            )),
            b"GC" => {
                let c = astro::civil_from_unix(now.unix);
                line(format!(
                    "{:02}/{:02}/{:02}",
                    c.month,
                    c.day,
                    c.year.rem_euclid(100)
                ))
            }
            [b'S', b'G' | b'L' | b't' | b'g', ..] => {
                self.note("time or place from the app: acknowledged, ignored");
                Some(b"1".to_vec())
            }
            [b'S', b'C', ..] => {
                self.note(&format!(
                    "date from the app: acknowledged, ignored; answered in the form '{}'",
                    self.server.config.sc_reply.name()
                ));
                Some(self.server.config.sc_reply.bytes().to_vec())
            }
            b"hP" | b"AA" | b"AP" | b"AL" | [b'M', b'g', ..] => {
                self.note("written without reading by INDI: ignored, no reply");
                None
            }
            b"GA" | b"GZ" => {
                let p = self
                    .position(shared, now)
                    .unwrap_or(Equatorial::new(0.0, 0.0));
                let site = shared.mount.site();
                let jd = astro::julian_date(now.unix);
                self.clock_check(now);
                let (alt, az) = astro::alt_az(
                    astro::j2000_to_date(p, jd),
                    astro::lst_deg(jd, site.longitude_east_deg),
                    site.latitude_deg,
                );
                line(if cmd == b"GA" {
                    codec::double_to_dms(alt, false, true, hp)
                } else {
                    codec::double_to_dms(az.rem_euclid(360.0), true, false, hp)
                })
            }
            b"GS" => {
                let jd = astro::julian_date(now.unix);
                self.clock_check(now);
                let lst = astro::lst_deg(jd, shared.mount.site().longitude_east_deg);
                line(codec::double_to_hms(lst / 15.0, true))
            }
            b"Gr" => {
                let t = self.target_served(shared, now);
                line(codec::double_to_hms(t.ra_deg / 15.0, hp))
            }
            b"Gd" => {
                let t = self.target_served(shared, now);
                line(codec::double_to_dms(t.dec_deg, false, true, hp))
            }
            b"GVP" => line(PRODUCT.into()),
            b"GVN" => line(env!("CARGO_PKG_VERSION").into()),
            b"GVD" => line(VERSION_DATE.into()),
            b"GVT" => line("00:00:00".into()),
            b"GW" => line(format!(
                "{}{}",
                char::from(shared.mount.mount_type().letter()),
                if shared.mount.position(now).is_some() {
                    "T2"
                } else {
                    "N1"
                }
            )),
            [b'G', ..] => {
                self.note("unknown :G…# frame: '#'");
                line(String::new())
            }
            _ => {
                self.note("unknown frame: no reply");
                None
            }
        }
    }

    fn goto(&mut self, shared: &mut Shared, now: Now) -> Vec<u8> {
        let Some((target, from)) = self.target(shared, now) else {
            self.note("goto (:MS#) refused, 2: no target (no :Sr and :Sd posed by any connection)");
            return b"2".to_vec();
        };
        match shared.mount.goto(target, now) {
            Ok(()) => {
                shared.held = Some(target);
                self.note(&format!(
                    "goto (:MS#) accepted, 0: {} J2000 ({from}); the held target now",
                    fmt_eq(target)
                ));
                b"0".to_vec()
            }
            Err(GotoRefusal::BelowMinimumAltitude {
                altitude_deg,
                minimum_deg,
            }) => {
                self.note(&format!(
                    "goto (:MS#) refused, 1: {} J2000 ({from}) at altitude {altitude_deg:+.2}°, under the minimum {minimum_deg:+.2}°",
                    fmt_eq(target)
                ));
                b"1".to_vec()
            }
            Err(GotoRefusal::Other(why)) => {
                self.note(&format!(
                    "goto (:MS#) refused, 2: {} J2000 ({from}): {why}",
                    fmt_eq(target)
                ));
                b"2".to_vec()
            }
        }
    }

    fn sync(&mut self, shared: &mut Shared, now: Now) {
        let Some((target, from)) = self.target(shared, now) else {
            self.note(
                "sync (:CM#): nothing measured, no target (no :Sr and :Sd posed by any connection)",
            );
            return;
        };
        match shared.mount.sync(target, now) {
            SyncReport::Measured {
                dra_arcsec,
                ddec_arcsec,
                applied,
            } => self.note(&format!(
                "sync (:CM#), eye–tube offset on {} J2000 ({from}): target − position served = ΔRA·cosδ {dra_arcsec:+.1}″, ΔDec {ddec_arcsec:+.1}″ (J2000); {}",
                fmt_eq(target),
                if applied { "applied" } else { "not applied" }
            )),
            SyncReport::Impossible(why) => self.note(&format!(
                "sync (:CM#) on {} J2000 ({from}): nothing measured, {why}",
                fmt_eq(target)
            )),
        }
    }
}

/// Serves the apps on `listeners` until an error stops a listener for good. Each connection is
/// served by its own task; none is closed for inactivity.
pub async fn serve(server: Arc<Server>, listeners: Vec<TcpListener>) -> io::Result<()> {
    let mut tasks = Vec::new();
    for listener in listeners {
        let port = listener.local_addr()?.port();
        server
            .journal
            .program(&format!("listening on {}", listener.local_addr()?));
        tasks.push(tokio::spawn(accept(Arc::clone(&server), listener, port)));
    }
    for task in tasks {
        task.await.map_err(io::Error::other)?;
    }
    Ok(())
}

async fn accept(server: Arc<Server>, listener: TcpListener, port: u16) {
    loop {
        match listener.accept().await {
            Ok((stream, peer)) => {
                let conn = server.next_conn();
                server.journal.open(port, conn, &peer.to_string());
                tokio::spawn(connection(Arc::clone(&server), stream, port, conn));
            }
            Err(e) => {
                // Out of descriptors, or a connection reset before it was accepted: say it, wait a
                // little, go on.
                server
                    .journal
                    .program(&format!("accept on port {port}: {e}"));
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        }
    }
}

async fn connection(server: Arc<Server>, mut stream: TcpStream, port: u16, conn: u64) {
    let journal = server.journal.clone();
    if let Err(e) = stream.set_nodelay(true) {
        journal.note(port, conn, &format!("TCP_NODELAY not set: {e}"));
    }
    let mut session = Session::new(server, port, conn);
    let mut buf = vec![0u8; 4096];
    loop {
        let n = match stream.read(&mut buf).await {
            Ok(0) => {
                journal.close(port, conn, "closed by the client");
                return;
            }
            Ok(n) => n,
            Err(e) => {
                journal.close(port, conn, &format!("read: {e}"));
                return;
            }
        };
        journal.rx(port, conn, &buf[..n]);
        for reply in session.input(&buf[..n]) {
            if let Err(e) = stream.write_all(&reply).await {
                journal.close(port, conn, &format!("write: {e}"));
                return;
            }
            journal.tx(port, conn, &reply);
        }
    }
}
