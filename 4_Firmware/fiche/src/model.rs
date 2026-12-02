//! The fiche in memory: one type per object of the contract, its fields in the order of its
//! tables, its values in the units it writes (SI, but for the board's own values and a line's wave
//! number). A list the contract marks *open* has an `Unknown` value, which a later minor may carry
//! (§ 10.4); a closed list has none. A value the reader does not know how to read — the value of a
//! term of an unknown kind, a configuration value of a form it does not know — is `Unread`.

use sha2::{Digest, Sha256 as Hasher};
use std::fmt;

macro_rules! closed {
    ($(#[$m:meta])* $t:ident { $($(#[$vm:meta])* $v:ident = $s:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $t { $($(#[$vm])* $v),* }
        impl $t {
            /// Its name in the fiche.
            pub fn name(&self) -> &'static str {
                match self { $(Self::$v => $s),* }
            }
            pub(crate) fn from_name(s: &str) -> Option<Self> {
                match s { $($s => Some(Self::$v),)* _ => None }
            }
        }
    };
}

macro_rules! open {
    ($(#[$m:meta])* $t:ident { $($(#[$vm:meta])* $v:ident = $s:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $t {
            $($(#[$vm])* $v,)*
            /// A value of a later minor (§ 10.4), shown as it is.
            Unknown(String),
        }
        impl $t {
            /// Its name in the fiche.
            pub fn name(&self) -> &str {
                match self { $(Self::$v => $s,)* Self::Unknown(s) => s }
            }
            pub(crate) fn from_name(s: &str) -> Self {
                match s { $($s => Self::$v,)* _ => Self::Unknown(s.to_owned()) }
            }
        }
    };
}

/// A SHA-256 sum: 64 lowercase hexadecimal digits.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sha256(String);

impl Sha256 {
    /// The sum written as 64 lowercase hexadecimal digits, or `None`.
    pub fn parse(text: &str) -> Option<Self> {
        (text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
            .then(|| Self(text.to_owned()))
    }

    /// The sum of `bytes`.
    pub fn of(bytes: &[u8]) -> Self {
        let digest = Hasher::digest(bytes);
        let mut s = String::with_capacity(64);
        for b in digest {
            s.push(char::from(b"0123456789abcdef"[usize::from(b >> 4)]));
            s.push(char::from(b"0123456789abcdef"[usize::from(b & 15)]));
        }
        Self(s)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Sha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The identity of a mount, `[a-z0-9-]{1,64}`: the name of its directory (§§ 3, 11).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MountId(String);

impl MountId {
    /// The identity, if `text` is one.
    pub fn new(text: &str) -> Option<Self> {
        (!text.is_empty()
            && text.len() <= 64
            && text
                .bytes()
                .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-')))
        .then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

closed!(
    /// An axis of the board, in its order (§ 4).
    Axis { Axis1 = "axis1", Axis2 = "axis2" }
);

/// A measure: the estimate and its standard uncertainty (1σ), in the same unit (§ 2, rule 2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mesure {
    pub est: f64,
    pub sigma: f64,
}

/// One version of the fiche (§ 1). `format` and `format_version` are not fields: the crate writes
/// its own (`FORMAT`, `FORMAT_VERSION`), and a reading says which minor it read.
#[derive(Clone, Debug, PartialEq)]
pub struct Fiche {
    pub mount: Mount,
    pub lineage: Lineage,
    pub axes: Axes,
    /// Sorted by `id` when written (§ 10.3).
    pub terms: Vec<Term>,
    /// Sorted by `id` when written.
    pub prescriptions: Vec<Prescription>,
    /// Sorted by `id` when written.
    pub settings: Vec<Setting>,
}

// ---------------------------------------------------------------------------------------- § 3

#[derive(Clone, Debug, PartialEq)]
pub struct Mount {
    pub id: MountId,
    pub family: Family,
    /// In `altaz` only.
    pub variant: Option<Variant>,
}

closed!(Family { Eq = "eq", Altaz = "altaz" });

open!(Variant { Dobson = "dobson", Seestar = "seestar" });

#[derive(Clone, Debug, PartialEq)]
pub struct Lineage {
    pub parent: Parent,
    pub algorithm: Algorithm,
    /// At least one; sorted by `name` when written, their `id` `r1`, `r2`… in that order.
    pub recordings: Vec<Recording>,
    pub declaration: Declaration,
    pub budget: Budget,
    pub imaging: Imaging,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Parent {
    None,
    Version { sha256: Sha256 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Algorithm {
    pub software: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    pub id: String,
    pub name: String,
    pub bytes: u64,
    pub sha256: Sha256,
    pub utc: Utc,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Utc {
    /// ISO 8601 UTC, `YYYY-MM-DDTHH:MM:SS[.fff]Z`.
    Established {
        first: String,
        last: String,
    },
    NotEstablished,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Declaration {
    Declared { sha256: Sha256 },
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Budget {
    pub holding: Holding,
    pub pointing: Pointing,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Holding {
    Given { rms_rad: f64, exposure_s: f64 },
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pointing {
    Given { peak_rad: f64 },
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Imaging {
    Given { scale_rad_per_px: f64 },
    None,
}

// ---------------------------------------------------------------------------------------- § 4

#[derive(Clone, Debug, PartialEq)]
pub struct Axes {
    pub axis1: AxisModel,
    pub axis2: AxisModel,
}

impl Axes {
    pub fn get(&self, axis: Axis) -> &AxisModel {
        match axis {
            Axis::Axis1 => &self.axis1,
            Axis::Axis2 => &self.axis2,
        }
    }
}

/// An axis: its role on the sky and its chain of stages.
#[derive(Clone, Debug, PartialEq)]
pub struct AxisModel {
    pub role: Role,
    pub chain: Chain,
}

closed!(Role { Ra = "ra", Dec = "dec", Az = "az", Alt = "alt" });

#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    pub origin: Origin,
    /// From the motor's shaft to the axis; `None` if and only if `origin` is `Unknown`.
    pub stages: Option<Vec<Stage>>,
}

closed!(Origin {
    Declared = "declared",
    Identified = "identified",
    DeclaredVerified = "declared_verified",
    DeclaredContradicted = "declared_contradicted",
    Unknown = "unknown",
});

#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    /// `s1`, `s2`…, in order.
    pub id: String,
    pub stage_type: StageType,
    pub ratio: StageRatio,
    pub teeth: Option<Teeth>,
}

open!(StageType {
    Direct = "direct",
    Belt = "belt",
    Spur = "spur",
    Worm = "worm",
    Harmonic = "harmonic",
});

#[derive(Clone, Debug, PartialEq)]
pub enum StageRatio {
    Declared { value: f64 },
    Identified { measure: Mesure },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Teeth {
    pub input: u64,
    pub output: u64,
}

// ---------------------------------------------------------------------------------------- § 5

/// A term (§ 5.1). Its optional fields are present or absent according to its status (§ 5.2).
#[derive(Clone, Debug, PartialEq)]
pub struct Term {
    pub id: String,
    pub axis: Axis,
    pub kind: Kind,
    pub domain: Domain,
    pub attachment: Option<Attachment>,
    pub status: Status,
    pub value: Option<TermValue>,
    pub effect: Option<Effect>,
    pub remaining: Option<Remaining>,
    pub provenance: Option<Provenance>,
    pub validity: Option<Validity>,
}

open!(
    /// The seven kinds of the catalogue (§ 6).
    Kind {
        Ratio = "ratio",
        Line = "line",
        FullStepError = "full_step_error",
        Stiffness = "stiffness",
        Backlash = "backlash",
        Resonance = "resonance",
        GeometricResidual = "geometric_residual",
    }
);

impl Kind {
    /// The seven kinds of the format 1.0.
    pub const CATALOGUE: [Kind; 7] = [
        Kind::Ratio,
        Kind::Line,
        Kind::FullStepError,
        Kind::Stiffness,
        Kind::Backlash,
        Kind::Resonance,
        Kind::GeometricResidual,
    ];

    /// The domain its kind fixes (§ 6), `None` for an unknown kind.
    pub fn domain(&self) -> Option<Domain> {
        Some(match self {
            Kind::Line | Kind::FullStepError => Domain::MotorAngle,
            Kind::GeometricResidual => Domain::AxisPosition,
            Kind::Ratio | Kind::Stiffness | Kind::Backlash | Kind::Resonance => Domain::Scalar,
            Kind::Unknown(_) => return None,
        })
    }
}

closed!(Domain {
    MotorAngle = "motor_angle",
    AxisPosition = "axis_position",
    Scalar = "scalar",
});

#[derive(Clone, Debug, PartialEq)]
pub enum Attachment {
    /// `stage` is a stage of the term's axis, or `motor`; `line` is a line's own fields.
    Attached {
        stage: String,
        line: Option<LineAttachment>,
    },
    Unattached,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineAttachment {
    pub part: Part,
    pub harmonic: u64,
    pub expected_k: f64,
}

open!(Part {
    InputShaft = "input_shaft",
    OutputShaft = "output_shaft",
    Meshing = "meshing",
    Wave = "wave",
});

/// The five statuses (§ 5.2), a closed list.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Compensated(By),
    Prescribed {
        prescription: String,
    },
    Reported {
        why: Why,
    },
    NotIdentifiable {
        confounded_with: Vec<Confound>,
        needs: Vec<Need>,
    },
    NotMeasured {
        needs: Vec<Need>,
    },
}

impl Status {
    /// Its `state` in the fiche.
    pub fn name(&self) -> &'static str {
        match self {
            Status::Compensated(_) => "compensated",
            Status::Prescribed { .. } => "prescribed",
            Status::Reported { .. } => "reported",
            Status::NotIdentifiable { .. } => "not_identifiable",
            Status::NotMeasured { .. } => "not_measured",
        }
    }

    /// Whether the status carries numbers: `compensated`, `prescribed`, `reported`.
    pub fn is_measured(&self) -> bool {
        matches!(
            self,
            Status::Compensated(_) | Status::Prescribed { .. } | Status::Reported { .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum By {
    Cyclops,
    Board { setting: String },
    Prescription { prescription: String },
}

closed!(Why {
    BelowBudget = "below_budget",
    NotCompensable = "not_compensable",
});

#[derive(Clone, Debug, PartialEq)]
pub enum Confound {
    Term { term: String },
    Effect { effect: EffectCode },
}

open!(EffectCode {
    StickSlip = "stick_slip",
    Refraction = "refraction",
    PolarAlignment = "polar_alignment",
});

/// What would measure or identify a term (§ 5.2), an open list.
#[derive(Clone, Debug, PartialEq)]
pub enum Need {
    Sensor {
        sensor: Sensor,
    },
    Protocol {
        protocol: String,
    },
    /// A side of the meridian that is missing (`east` or `west`).
    Coverage {
        pier_side: PierSide,
    },
    Sky,
    Unknown {
        kind: String,
    },
}

closed!(Sensor {
    AngleSensor = "angle_sensor",
    Accelerometer = "accelerometer",
    Gyro = "gyro",
});

closed!(PierSide { East = "east", West = "west", None = "none" });

/// The value of a term, by kind (§ 6).
#[derive(Clone, Debug, PartialEq)]
pub enum TermValue {
    Ratio(RatioValue),
    Line(LineValue),
    FullStepError(FullStepValue),
    Stiffness(StiffnessValue),
    Backlash(BacklashValue),
    Resonance(ResonanceValue),
    GeometricResidual(GeometricValue),
    /// The value of a term of a kind this reader does not know (§ 10.4): not read.
    Unread,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RatioValue {
    pub motor_turns_per_axis_turn: Mesure,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineValue {
    /// Cycles per motor turn.
    pub k: Mesure,
    pub amplitude_rad: Mesure,
    /// In (−π, π].
    pub phase_rad: Mesure,
    pub phase_origin: PhaseOrigin,
    pub nonrepeatable_rad: Option<Mesure>,
}

/// The origin of the motor angle a phase is referred to (§ 6.2), a closed list.
#[derive(Clone, Debug, PartialEq)]
pub enum PhaseOrigin {
    Session { recording: String },
    Electrical,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FullStepValue {
    pub points: Vec<FullStepPoint>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FullStepPoint {
    pub current: Current,
    pub harmonics: Vec<Harmonic>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Harmonic {
    pub k: Mesure,
    pub amplitude_rad: Mesure,
    pub phase_rad: Mesure,
    pub phase_origin: PhaseOrigin,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StiffnessValue {
    pub positive: Spring,
    pub negative: Spring,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spring {
    pub soft_n_m_per_rad: Mesure,
    pub hard_n_m_per_rad: Mesure,
    pub hard_threshold_n_m: Mesure,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BacklashValue {
    pub lost_motion_rad: Mesure,
    pub hysteresis_rad: Mesure,
    pub signature: Signature,
}

open!(Signature {
    DeadZone = "dead_zone",
    SoftHardening = "soft_hardening",
    Elastic = "elastic",
});

#[derive(Clone, Debug, PartialEq)]
pub struct ResonanceValue {
    pub frequency_hz: Mesure,
    pub damping_ratio: Mesure,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GeometricValue {
    pub pier_side: PierSide,
    pub axis1_nodes_rad: Vec<f64>,
    pub axis2_nodes_rad: Vec<f64>,
    /// `residual_rad[i][j]` at the node (`axis1_nodes_rad[i]`, `axis2_nodes_rad[j]`).
    pub residual_rad: Vec<Vec<Mesure>>,
}

/// The effect of a term, computed by the characterisation, and its verdict (§ 5.3).
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub sky_peak_rad: f64,
    pub sky_rms_rad: f64,
    pub pixels: Pixels,
    pub verdict: Verdict,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pixels {
    Computed { peak: f64 },
    NoScale,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Judged {
        budget: BudgetKind,
        result: Comparison,
    },
    NoBudget,
}

closed!(BudgetKind { Holding = "holding", Pointing = "pointing" });

closed!(Comparison { Above = "above", Within = "within" });

#[derive(Clone, Debug, PartialEq)]
pub enum Remaining {
    Measured(Effect),
    NotMeasured,
}

/// Where a value, or an attempt, comes from (§ 5.4).
#[derive(Clone, Debug, PartialEq)]
pub struct Provenance {
    pub recordings: Vec<String>,
    pub protocol: String,
    pub sources: Vec<Source>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Board,
    Sky {
        floor_rad: f64,
    },
    AngleSensor {
        floor_rad: f64,
    },
    Accelerometer {
        floor_m_per_s2: f64,
    },
    Gyro {
        floor_rad_per_s: f64,
    },
    /// A source of a later minor.
    Unknown {
        kind: String,
    },
}

/// The configuration a term holds for (§ 5.5).
#[derive(Clone, Debug, PartialEq)]
pub struct Validity {
    pub depends_on: Vec<Dependency>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dependency {
    pub variable: Variable,
    /// Present if and only if the variable is per axis.
    pub axis: Option<Axis>,
    pub at_measure: AtMeasure,
}

/// The value of a variable at the measure (§ 5.5), a closed list of forms.
#[derive(Clone, Debug, PartialEq)]
pub enum AtMeasure {
    Equals(ConfigValue),
    OneOf(Vec<ConfigValue>),
    /// Bounds included, for a variable whose value is a number.
    Range {
        min: f64,
        max: f64,
    },
    Unknown,
    /// Known, in a form this reader does not read: a variable of a later minor, or one whose form
    /// the format does not fix yet (`chopper`).
    Unread,
}

open!(
    /// The variables of the configuration (§ 5.5), an open list.
    Variable {
        Current = "current",
        Reduction = "reduction",
        StepsPerTurn = "steps_per_turn",
        Microsteps = "microsteps",
        Reversed = "reversed",
        Silent = "silent",
        Chopper = "chopper",
        PhaseTable = "phase_table",
        BacklashSetting = "backlash_setting",
        Driver = "driver",
        Optics = "optics",
        Camera = "camera",
        Finder = "finder",
        Load = "load",
        Temperature = "temperature",
    }
);

/// The form of a configuration value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    Current,
    Integer,
    Flag,
    Text,
    /// `"none"`, or a SHA-256 sum.
    PhaseTable,
    Backlash,
    Driver,
    Number,
}

impl Variable {
    /// Whether the variable is per axis; `None` for a variable this reader does not know.
    pub fn per_axis(&self) -> Option<bool> {
        Some(match self {
            Variable::Current
            | Variable::Reduction
            | Variable::StepsPerTurn
            | Variable::Microsteps
            | Variable::Reversed
            | Variable::Silent
            | Variable::Chopper
            | Variable::PhaseTable
            | Variable::BacklashSetting => true,
            Variable::Driver
            | Variable::Optics
            | Variable::Camera
            | Variable::Finder
            | Variable::Load
            | Variable::Temperature => false,
            Variable::Unknown(_) => return None,
        })
    }

    /// The form of its value; `None` where the format does not fix one (`chopper`, § 14) or the
    /// variable is unknown.
    pub(crate) fn form(&self) -> Option<Form> {
        Some(match self {
            Variable::Current => Form::Current,
            Variable::Reduction | Variable::StepsPerTurn | Variable::Microsteps => Form::Integer,
            Variable::Reversed | Variable::Silent => Form::Flag,
            Variable::PhaseTable => Form::PhaseTable,
            Variable::BacklashSetting => Form::Backlash,
            Variable::Driver => Form::Driver,
            Variable::Optics | Variable::Camera | Variable::Finder | Variable::Load => Form::Text,
            Variable::Temperature => Form::Number,
            Variable::Chopper | Variable::Unknown(_) => return None,
        })
    }
}

/// The value `V` of a configuration variable, in the form its source publishes (§ 5.5): the
/// equality is judged on it, exactly.
#[derive(Clone, Debug, PartialEq)]
pub enum ConfigValue {
    Current(Current),
    /// `reduction` (× 1000), `steps_per_turn`, `microsteps` (the exponent).
    Integer(u64),
    /// `reversed`, `silent`.
    Flag(bool),
    /// `optics`, `camera`, `finder`, `load`; `phase_table` (`"none"` or a SHA-256 sum).
    Text(String),
    Backlash(BacklashSetting),
    Driver(Driver),
    /// `temperature`, in kelvins.
    Number(f64),
}

/// A current, in the board's mA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Current {
    pub low_ma: u64,
    pub high_ma: u64,
}

/// The board's backlash setting, in its arcseconds and its multiple of the sidereal rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BacklashSetting {
    pub arcsec: u64,
    pub rate: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Driver {
    pub axis_driver: u64,
    pub board: u64,
}

// ---------------------------------------------------------------------------------------- § 7

#[derive(Clone, Debug, PartialEq)]
pub struct Prescription {
    pub id: String,
    pub axis: Option<Axis>,
    pub action: Action,
    pub cost: Cost,
    pub justification: Justification,
    pub state: PrescriptionState,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    ImbalanceMass {
        mass_kg: f64,
        arm_m: f64,
        /// 1 or −1.
        torque_sign: i64,
    },
    BeltTension {
        tension_n: f64,
    },
    /// An action of a later minor.
    Unknown {
        kind: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cost {
    pub torque: TorqueCost,
    pub goto_margin: GotoMarginCost,
    pub wear: WearCost,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TorqueCost {
    Computed { n_m: f64 },
    NotComputed,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GotoMarginCost {
    Measured { fraction: f64 },
    NotMeasured,
}

#[derive(Clone, Debug, PartialEq)]
pub enum WearCost {
    Assessed { level: WearLevel },
    NotAssessed,
}

closed!(WearLevel { Low = "low", Moderate = "moderate", High = "high" });

#[derive(Clone, Debug, PartialEq)]
pub struct Justification {
    pub terms: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PrescriptionState {
    pub state: PrescriptionStep,
    /// The last equal to `state`.
    pub history: Vec<HistoryEntry<PrescriptionStep>>,
}

closed!(PrescriptionStep {
    Proposed = "proposed",
    Applied = "applied",
    Declined = "declined",
});

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryEntry<S> {
    pub state: S,
    pub at: At,
}

#[derive(Clone, Debug, PartialEq)]
pub enum At {
    ThisVersion,
    Version { sha256: Sha256 },
    Recording { recording: String },
}

// ---------------------------------------------------------------------------------------- § 8

#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub id: String,
    pub axis: Option<Axis>,
    pub kind: SettingKind,
    /// In the board's units.
    pub board_value: BoardValue,
    pub previous: BoardValue,
    pub volatile: bool,
    pub justification: SettingJustification,
    pub state: SettingState,
}

open!(SettingKind {
    Reduction = "reduction",
    StepsPerTurn = "steps_per_turn",
    Current = "current",
    Chopper = "chopper",
    Microsteps = "microsteps",
    Backlash = "backlash",
    Reversed = "reversed",
    SiderealClock = "sidereal_clock",
    PhaseTable = "phase_table",
});

impl SettingKind {
    /// The form of its value; `None` where the format does not fix one (`chopper`,
    /// `sidereal_clock`, § 14) or the kind is unknown.
    pub(crate) fn form(&self) -> Option<Form> {
        Some(match self {
            SettingKind::Reduction | SettingKind::StepsPerTurn | SettingKind::Microsteps => {
                Form::Integer
            }
            SettingKind::Current => Form::Current,
            SettingKind::Backlash => Form::Backlash,
            SettingKind::Reversed => Form::Flag,
            SettingKind::PhaseTable => Form::PhaseTable,
            SettingKind::Chopper | SettingKind::SiderealClock | SettingKind::Unknown(_) => {
                return None;
            }
        })
    }
}

/// A board value of a setting.
#[derive(Clone, Debug, PartialEq)]
pub enum BoardValue {
    Known(ConfigValue),
    /// In a form this reader does not read (a kind of a later minor).
    Unread,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingJustification {
    pub terms: Vec<String>,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Evidence {
    /// A measured quantity and the step of the board's format, each under its key
    /// (`measured_<unit>`, `resolution_<unit>`).
    Measured {
        measured_key: String,
        measured: Mesure,
        resolution_key: String,
        resolution: f64,
    },
    Compared {
        candidates: Vec<Candidate>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub board_value: BoardValue,
    pub sky_rms_rad: Mesure,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingState {
    pub state: SettingStep,
    pub history: Vec<HistoryEntry<SettingStep>>,
    /// Under `refused` only, and then present.
    pub previous_restored: Option<Restored>,
}

closed!(SettingStep {
    Proposed = "proposed",
    Tried = "tried",
    Validated = "validated",
    Refused = "refused",
});

#[derive(Clone, Debug, PartialEq)]
pub enum Restored {
    ReadBack { at: At },
    NotReadBack,
}
