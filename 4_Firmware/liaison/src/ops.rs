// SOURCE: cyclops — 4_Firmware/liaison/src/ops.rs, the table of the liaison's operations
// AUTHOR: engineer
// DATE: 2026-10-17 (the operation of the rate offset, the first that writes: 2026-10-18, #163; `since` removed, protocol 2.0: 2026-10-21, #310)
// STATUS: active

//! **The operations** (Q1 of the architecture note). A client — the pointing, later — asks the
//! liaison for an operation by name; the liaison runs it from its first frame to its last,
//! serialised with everything else on the line, and answers its result or a refusal with its
//! reason. A client that leaves in the middle never leaves the line half-way: the operation runs to
//! its end, and its response has nowhere to go (the event `orphaned`).
//!
//! The table is **extensible**: an operation is a line of [`OPERATIONS`] — a name, how its outcome
//! is judged, what it runs, and the protocol version that added it (`since`). Adding one is a
//! minor version of the protocol and changes no existing client; a name not in the table is
//! refused `unknown_action`, and so is an operation newer than the version a client said in its
//! `hello` ([`known_to`]; `7_Docs/contrat-socket-liaison.md` § 10.7). `mount.read_commissioning`,
//! in `2.1`, is the first operation added in a minor of `2.x`: it brought `since` back, which #310
//! had removed when every operation dated from `2.0` or before. **The operations of #142 are readings** of
//! the closed set (CT §§ 3 and 8) that the liaison needs for itself or that the pointing will
//! read. They reach the line only through [`Reader`], which takes a [`Frame`]: no frame outside
//! the closed set can be sent this way.
//!
//! **The operation of the rate offset** (#163, K4; CT § 6.4 ; `7_Docs/contrat-socket-liaison.md`
//! § 4.5) is the first that writes: `mount.set_rate_offset` and `mount.cancel_rate_offset`. Their
//! frames are [`crate::frame::WriteFrame`], built by the liaison from the values asked, in
//! canonical form; they keep the mark, the lease and the owner, which only the engine holds: they
//! are [`Own`] operations, run by the engine (`engine/rate.rs`). Their arguments are checked here,
//! before anything is queued ([`rates`]). The other operations of CT § 6 (the sync, the centring
//! goto, OPM) come with points 3 and 5, with their writing frames and the guard of intent their
//! name carries (CT § 8).
//!
//! **The reading of the commissioning** (`7_Docs/contrat-mise-en-service.md` § 3): [`commissioning`]
//! reads `:GVb#`, `:GVB#`, `:GXCS#` — readings of the closed set (CT § 3.1) — for the opening, a
//! relayed frame, the periodic re-reading and `mount.read_commissioning`, and hands what it read
//! to the liaison ([`Reader::learn_commissioning`]): the points, and from the same `:GXCS#` the
//! configuration of the motors (`7_Docs/contrat-enregistrement.md` § 10, S1).

use cyclops_messages::liaison::{
    CheckResult, Hypotheses, Model, MountReading, MountStatus, Settings, Site, Versions, action,
};
use cyclops_messages::liaison::{Commissioning, ReadCause};
use cyclops_messages::{Judged, Readback, Reason, Version};
use serde_json::Value;

use crate::commissioning::Reading;
use crate::frame::{DEC_RATE_BOUND, Frame, RA_RATE_BOUND, dms_degrees};
use cyclops_messages::liaison::Rates;

/// A refusal, with its reason from the single table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub reason: Reason,
    pub detail: String,
}

/// What an operation sees of the liaison: the readings of the closed set, and what it learns.
pub trait Reader {
    /// One exchange (D1 to D4): the frame, its reply checked against its form, `#` included.
    fn read(&mut self, frame: Frame) -> Result<Vec<u8>, Refusal>;
    /// A fresh `:GXAS#`, which becomes the liaison's last reading.
    fn read_state(&mut self) -> Result<(Readback, MountStatus), Refusal>;
    /// The product and version read.
    fn learn_versions(&mut self, versions: Versions);
    /// Refraction and encoder mode read.
    fn learn_settings(&mut self, settings: Settings);
    /// The site read.
    fn learn_site(&mut self, site: Site);
    /// The model read.
    fn learn_model(&mut self, model: Model);
    /// A reading of the commissioning, for `cause`: the commissioning as the liaison publishes it
    /// after it.
    fn learn_commissioning(&mut self, reading: Reading, cause: ReadCause) -> Commissioning;
    /// The hypotheses as the liaison knows them.
    fn hypotheses(&self) -> Hypotheses;
    /// Now, `CLOCK_BOOTTIME`, nanoseconds.
    fn now_ns(&self) -> u64;
}

/// An operation's body: its arguments in, its result out.
pub type Run = fn(&mut dyn Reader, &Value) -> Result<Value, Refusal>;

/// An operation judged on a readback: the reading made after its frames, and what it returned.
pub type Judge = fn(Readback, &MountStatus, Value) -> Result<Value, Refusal>;

/// The arguments an operation takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Args {
    /// None: `null`, or an empty object ([`no_arguments`]).
    None,
    /// ρ and δ, two finite numbers within `‹borne›` ([`rates`]).
    Rates,
}

/// An operation the engine runs itself, because it keeps what the operation writes (the mark,
/// the lease, the owner): the operation of the rate offset. It judges itself on its readback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    SetRateOffset,
    CancelRateOffset,
}

/// A line of the table.
pub struct Operation {
    pub name: &'static str,
    pub judged: Judged,
    pub args: Args,
    pub run: Run,
    /// For [`Judged::Readback`]: the judgement on the reading the liaison makes after `run`.
    pub judge: Option<Judge>,
    /// Run by the engine instead of `run`.
    pub own: Option<Own>,
    /// The protocol version that added it: a client that said an older one in its `hello` does not
    /// know it, and is answered `unknown_action` (`7_Docs/contrat-socket-liaison.md` § 10.7).
    pub since: Version,
}

/// The operations of `2.0` and before: #142's, the rate offset's.
const V2_0: Version = Version { major: 2, minor: 0 };
/// The reading of the commissioning (#363).
const V2_1: Version = Version { major: 2, minor: 1 };

/// Whether a client that said `protocol` in its `hello` knows `op`.
pub fn known_to(op: &Operation, protocol: Version) -> bool {
    protocol >= op.since
}

/// The liaison's operations.
pub const OPERATIONS: [Operation; 9] = [
    Operation {
        name: action::IDENTIFY,
        judged: Judged::Reply,
        args: Args::None,
        run: identify,
        judge: None,
        own: None,
        since: V2_0,
    },
    Operation {
        name: action::READ_STATE,
        judged: Judged::Readback,
        args: Args::None,
        run: nothing,
        judge: Some(the_reading),
        own: None,
        since: V2_0,
    },
    Operation {
        name: action::READ_SITE,
        judged: Judged::Reply,
        args: Args::None,
        run: read_site,
        judge: None,
        own: None,
        since: V2_0,
    },
    Operation {
        name: action::READ_SETTINGS,
        judged: Judged::Reply,
        args: Args::None,
        run: read_settings,
        judge: None,
        own: None,
        since: V2_0,
    },
    Operation {
        name: action::CHECK,
        judged: Judged::Reply,
        args: Args::None,
        run: check,
        judge: None,
        own: None,
        since: V2_0,
    },
    Operation {
        name: action::READ_MODEL,
        judged: Judged::Reply,
        args: Args::None,
        run: read_model,
        judge: None,
        own: None,
        since: V2_0,
    },
    Operation {
        name: action::SET_RATE_OFFSET,
        judged: Judged::Readback,
        args: Args::Rates,
        run: nothing,
        judge: None,
        own: Some(Own::SetRateOffset),
        since: V2_0,
    },
    Operation {
        name: action::CANCEL_RATE_OFFSET,
        judged: Judged::Readback,
        args: Args::None,
        run: nothing,
        judge: None,
        own: Some(Own::CancelRateOffset),
        since: V2_0,
    },
    Operation {
        name: action::READ_COMMISSIONING,
        judged: Judged::Reply,
        args: Args::None,
        run: read_commissioning,
        judge: None,
        own: None,
        since: V2_1,
    },
];

/// The operation of that name.
pub fn find(name: &str) -> Option<&'static Operation> {
    OPERATIONS.iter().find(|op| op.name == name)
}

/// The arguments of the operations of #142: none (`null`, or an empty object).
pub fn no_arguments(args: &Value) -> bool {
    match args {
        Value::Null => true,
        Value::Object(map) => map.is_empty(),
        _ => false,
    }
}

fn bad(detail: String) -> Refusal {
    Refusal {
        reason: Reason::BadRequest,
        detail,
    }
}

/// The arguments of `mount.set_rate_offset` (CT § 6.4, step 0 ; the socket's contract § 4.5):
/// exactly `ra_rate` and `dec_rate`, two JSON numbers, finite once decoded — else `bad_request`
/// [architect, 2026-10-17: « refuser ce qui n'est pas fini »]; |ρ| ≤ 1 and |δ| ≤ 15, `‹borne›` —
/// else `out_of_range`. Nothing reaches the line either way.
pub fn rates(args: &Value) -> Result<Rates, Refusal> {
    let Value::Object(map) = args else {
        return Err(bad(format!(
            "mount.set_rate_offset takes {{\"ra_rate\": ρ, \"dec_rate\": δ}}, not {args}"
        )));
    };
    if let Some(extra) = map
        .keys()
        .find(|k| !matches!(k.as_str(), "ra_rate" | "dec_rate"))
    {
        return Err(bad(format!("an argument too many: {extra:?}")));
    }
    let number = |name: &str| -> Result<f64, Refusal> {
        let value = map
            .get(name)
            .ok_or_else(|| bad(format!("the argument {name:?} is missing")))?;
        let v = value
            .as_f64()
            .ok_or_else(|| bad(format!("{name} is not a number: {value}")))?;
        if v.is_finite() {
            Ok(v)
        } else {
            Err(bad(format!("{name} is not finite")))
        }
    };
    let rates = Rates {
        ra_rate: number("ra_rate")?,
        dec_rate: number("dec_rate")?,
    };
    if rates.ra_rate.abs() > RA_RATE_BOUND || rates.dec_rate.abs() > DEC_RATE_BOUND {
        return Err(Refusal {
            reason: Reason::OutOfRange,
            detail: format!(
                "|ρ| ≤ {RA_RATE_BOUND} and |δ| ≤ {DEC_RATE_BOUND}″ per sidereal second (‹borne›, CT § 4.9): ρ {}, δ {}",
                rates.ra_rate, rates.dec_rate
            ),
        });
    }
    Ok(rates)
}

fn text(reply: &[u8]) -> String {
    String::from_utf8_lossy(&reply[..reply.len().saturating_sub(1)]).into_owned()
}

fn to_value<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("a result encodes")
}

fn versions(r: &mut dyn Reader) -> Result<Versions, Refusal> {
    let product = text(&r.read(Frame::Gvp)?);
    let version = text(&r.read(Frame::Gvn)?);
    let versions = Versions { product, version };
    r.learn_versions(versions.clone());
    Ok(versions)
}

fn identify(r: &mut dyn Reader, _: &Value) -> Result<Value, Refusal> {
    Ok(to_value(&versions(r)?))
}

fn nothing(_: &mut dyn Reader, _: &Value) -> Result<Value, Refusal> {
    Ok(Value::Null)
}

fn the_reading(readback: Readback, status: &MountStatus, _: Value) -> Result<Value, Refusal> {
    Ok(to_value(&MountReading {
        reading: readback.reading,
        read_at_ns: readback.at_ns,
        age_ns: 0,
        status: status.clone(),
    }))
}

/// `:Gtf#`, `:Ggf#`.
pub fn site(r: &mut dyn Reader) -> Result<Site, Refusal> {
    let latitude = text(&r.read(Frame::Gtf)?);
    let longitude = text(&r.read(Frame::Ggf)?);
    let site = Site {
        latitude_deg: dms_degrees(&latitude).unwrap_or(f64::NAN),
        longitude_east_deg: -dms_degrees(&longitude).unwrap_or(f64::NAN),
        latitude,
        longitude,
        read_at_ns: r.now_ns(),
    };
    r.learn_site(site.clone());
    Ok(site)
}

fn read_site(r: &mut dyn Reader, _: &Value) -> Result<Value, Refusal> {
    Ok(to_value(&site(r)?))
}

/// `:GXrg#`, `:GXrt#`, `:GXEO#`.
pub fn settings(r: &mut dyn Reader) -> Result<Settings, Refusal> {
    let refraction_goto = r.read(Frame::Gxrg)?[0] == b'y';
    let refraction_tracking = r.read(Frame::Gxrt)?[0] == b'y';
    let encoder_sync_mode = r.read(Frame::Gxeo)?[0] - b'0';
    let settings = Settings {
        refraction_goto,
        refraction_tracking,
        encoder_sync_mode,
        read_at_ns: r.now_ns(),
    };
    r.learn_settings(settings.clone());
    Ok(settings)
}

fn read_settings(r: &mut dyn Reader, _: &Value) -> Result<Value, Refusal> {
    Ok(to_value(&settings(r)?))
}

/// Step 0 of the degradation's § 4.3, in the order of D5: the versions, refraction and encoders,
/// the site.
fn check(r: &mut dyn Reader, _: &Value) -> Result<Value, Refusal> {
    let versions = versions(r)?;
    let settings = settings(r)?;
    let site = site(r)?;
    Ok(to_value(&CheckResult {
        versions,
        settings,
        site,
        hypotheses: r.hypotheses(),
    }))
}

/// `:GXAn#`, `:GXAr#`, `:GXAf#`.
pub fn model(r: &mut dyn Reader) -> Result<Model, Refusal> {
    let stars = r.read(Frame::Gxan)?[0] - b'0';
    let rms = text(&r.read(Frame::Gxar)?);
    let terms = text(&r.read(Frame::Gxaf)?);
    let model = Model {
        stars,
        rms_arcsec: rms.parse::<f64>().ok(),
        rms,
        terms,
    };
    r.learn_model(model.clone());
    Ok(model)
}

fn read_model(r: &mut dyn Reader, _: &Value) -> Result<Value, Refusal> {
    Ok(to_value(&model(r)?))
}

/// What a reading of the commissioning reads (`7_Docs/contrat-mise-en-service.md` § 3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Every point: `:GVb#`, `:GVB#`, `:GXCS#` — at the opening, and on demand.
    All,
    /// `:GXCS#` alone, the microsteps and the configuration: `:GVb#` and `:GVB#` are constants of
    /// the compilation, another firmware comes only with a restart of the board, so a reopening.
    Configuration,
}

/// One reply `%d#` of the closed set, its form checked (`frame.rs`).
fn integer(reply: &[u8]) -> i32 {
    text(reply).parse().unwrap_or(i32::MIN)
}

/// Reads the points of `scope` into `reading`, stopping at the first exchange that fails.
fn read_points(r: &mut dyn Reader, scope: Scope, reading: &mut Reading) -> Result<(), Refusal> {
    if scope == Scope::All {
        let pair = r
            .read(Frame::Gvb)
            .and_then(|driver| Ok((integer(&driver), integer(&r.read(Frame::GvB)?))));
        reading.hardware = Some(pair.as_ref().copied().map_err(|_| ()));
        pair?;
    }
    let axes = r.read(Frame::Gxcs).map(|reply| {
        crate::gxcs::Gxcs::parse(&reply)
            .expect("a reply checked against its form")
            .axes()
    });
    reading.configuration = Some(axes.as_ref().cloned().map_err(|_| ()));
    axes.map(|_| ())
}

/// **A reading of the commissioning** for `cause`: the points of `scope`, read and handed to the
/// liaison — what was read before an exchange failed included, the points it did not read left
/// unread (§ 3.1). The tracking compensation is the last `:GXAS#`'s: no frame more (§ 2.3).
pub fn commissioning(
    r: &mut dyn Reader,
    cause: ReadCause,
    scope: Scope,
) -> Result<Commissioning, Refusal> {
    let mut reading = Reading::default();
    let read = read_points(r, scope, &mut reading);
    let state = r.learn_commissioning(reading, cause);
    read.map(|()| state)
}

fn read_commissioning(r: &mut dyn Reader, _: &Value) -> Result<Value, Refusal> {
    Ok(to_value(&commissioning(r, ReadCause::Request, Scope::All)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_unique_and_those_of_the_vocabulary() {
        let mut names: Vec<&str> = OPERATIONS.iter().map(|op| op.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), OPERATIONS.len());
        for name in [
            action::IDENTIFY,
            action::READ_STATE,
            action::READ_SITE,
            action::READ_SETTINGS,
            action::CHECK,
            action::READ_MODEL,
            action::SET_RATE_OFFSET,
            action::CANCEL_RATE_OFFSET,
            action::READ_COMMISSIONING,
        ] {
            assert!(find(name).is_some(), "{name}");
        }
        assert!(find("mount.sync").is_none());
        for op in &OPERATIONS {
            assert_eq!(
                op.judge.is_some() || op.own.is_some(),
                op.judged == Judged::Readback
            );
        }
    }

    /// § 10.7: an operation is known to a client of its version or later; none is newer than the
    /// liaison's protocol; the reading of the commissioning is `2.1`'s, unknown to `2.0`.
    #[test]
    fn an_action_newer_than_the_client_is_unknown_to_it() {
        let v = |minor| Version { major: 2, minor };
        let read = find(action::READ_COMMISSIONING).unwrap();
        assert!(!known_to(read, v(0)) && known_to(read, v(1)) && known_to(read, v(9)));
        assert!(known_to(find(action::CHECK).unwrap(), v(0)));
        assert!(known_to(find(action::SET_RATE_OFFSET).unwrap(), v(0)));
        for op in &OPERATIONS {
            assert!(op.since <= cyclops_messages::PROTOCOL, "{}", op.name);
        }
    }

    #[test]
    fn the_rates_are_two_finite_numbers_within_the_bound() {
        let ok = rates(&serde_json::json!({"ra_rate": -1, "dec_rate": 15.0})).unwrap();
        assert_eq!((ok.ra_rate, ok.dec_rate), (-1.0, 15.0));
        for (args, reason) in [
            (serde_json::json!(null), Reason::BadRequest),
            (serde_json::json!({"ra_rate": 0.1}), Reason::BadRequest),
            (
                serde_json::json!({"ra_rate": 0.1, "dec_rate": 0, "x": 1}),
                Reason::BadRequest,
            ),
            (
                serde_json::json!({"ra_rate": "NaN", "dec_rate": 0}),
                Reason::BadRequest,
            ),
            (
                serde_json::json!({"ra_rate": 1.0000001, "dec_rate": 0}),
                Reason::OutOfRange,
            ),
            (
                serde_json::json!({"ra_rate": 0, "dec_rate": -15.5}),
                Reason::OutOfRange,
            ),
        ] {
            assert_eq!(rates(&args).unwrap_err().reason, reason, "{args}");
        }
    }

    #[test]
    fn the_operations_of_142_take_no_arguments() {
        assert!(no_arguments(&Value::Null));
        assert!(no_arguments(&serde_json::json!({})));
        assert!(!no_arguments(&serde_json::json!({"ra": 1})));
        assert!(!no_arguments(&serde_json::json!(3)));
    }
}
