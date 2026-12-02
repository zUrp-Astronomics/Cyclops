// SOURCE: cyclops — 4_Firmware/estim/tests/invalid.rs, every refusal
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Every invalid input is refused by its typed error, and a refused input leaves the filter as it
//! was: NaN and infinities in every field, a step of zero or negative length, an R not symmetric or
//! not positive definite, a G not finite, a line of k ≤ 0, r ≤ 0, and the rest of each domain.

mod common;

use common::{Run, Scenario, Schedule};
use cyclops_estim::{
    Axis, Capacity, Error, Filter, Input, LineSpec, MAX_LINES, Measurement, Model, Planned, Prior,
    Quantity, Start,
};

const NAN: f64 = f64::NAN;
const INF: f64 = f64::INFINITY;

fn start() -> Start {
    Start {
        t: 0.0,
        command: [0.0; 2],
        geometry: [[1.0, 0.0], [0.0, 1.0]],
    }
}

fn build(
    edit: impl FnOnce(&mut Capacity, &mut Model, &mut Prior, &mut Start, &mut Vec<LineSpec>),
) -> Result<Filter, Error> {
    let scenario = Scenario::reference();
    let mut specs = scenario.specs();
    let mut capacity = scenario.capacity;
    let mut prior = scenario.prior;
    let mut start = start();
    let mut model = scenario.model(&[]);
    edit(
        &mut capacity,
        &mut model,
        &mut prior,
        &mut start,
        &mut specs,
    );
    model.lines = &specs;
    Filter::new(capacity, &model, prior, start)
}

/// An edit of a valid construction.
type Edit = Box<dyn Fn(&mut Capacity, &mut Model, &mut Prior, &mut Start, &mut Vec<LineSpec>)>;

#[test]
fn a_filter_refuses_an_invalid_construction() {
    use Error::{NotFinite as F, OutOfDomain as D};
    use Quantity as Q;
    assert!(build(|_, _, _, _, _| {}).is_ok());
    let cases: Vec<(Error, Edit)> = vec![
        (
            F(Q::DriftDensity),
            Box::new(|_, m, _, _, _| m.drift_density = NAN),
        ),
        (
            D(Q::DriftDensity),
            Box::new(|_, m, _, _, _| m.drift_density = -1e-30),
        ),
        (
            D(Q::NoiseDensity),
            Box::new(|_, m, _, _, _| m.noise_density = 0.0),
        ),
        (
            D(Q::NoiseDensity),
            Box::new(|_, m, _, _, _| m.noise_density = -1.0),
        ),
        (
            F(Q::NoiseDensity),
            Box::new(|_, m, _, _, _| m.noise_density = INF),
        ),
        (D(Q::Gate), Box::new(|_, m, _, _, _| m.gate = 0.0)),
        (F(Q::Gate), Box::new(|_, m, _, _, _| m.gate = INF)),
        (
            F(Q::Gain),
            Box::new(|_, m, _, _, _| m.response.gain[1][0] = NAN),
        ),
        (
            D(Q::Delay),
            Box::new(|_, m, _, _, _| m.response.delay[1] = -0.1),
        ),
        (
            F(Q::Delay),
            Box::new(|_, m, _, _, _| m.response.delay[0] = INF),
        ),
        (
            F(Q::Kappa),
            Box::new(|_, m, _, _, _| m.response.falling[1].kappa = NAN),
        ),
        (
            D(Q::Tau),
            Box::new(|_, m, _, _, _| m.response.rising[0].tau = 0.0),
        ),
        (
            F(Q::Tau),
            Box::new(|_, m, _, _, _| m.response.falling[0].tau = -INF),
        ),
        (D(Q::Wavenumber(1)), Box::new(|_, _, _, _, l| l[1].k = 0.0)),
        (D(Q::Wavenumber(2)), Box::new(|_, _, _, _, l| l[2].k = -3.0)),
        (F(Q::Wavenumber(0)), Box::new(|_, _, _, _, l| l[0].k = NAN)),
        (D(Q::Rate(0)), Box::new(|_, _, _, _, l| l[0].rate = -0.1)),
        (F(Q::Rate(2)), Box::new(|_, _, _, _, l| l[2].rate = INF)),
        (
            D(Q::LineDensity(1)),
            Box::new(|_, _, _, _, l| l[1].density = -1e-20),
        ),
        (
            F(Q::LineDensity(0)),
            Box::new(|_, _, _, _, l| l[0].density = NAN),
        ),
        (D(Q::PriorGap), Box::new(|_, _, p, _, _| p.gap = 0.0)),
        (D(Q::PriorDrift), Box::new(|_, _, p, _, _| p.drift = -1.0)),
        (F(Q::PriorLine), Box::new(|_, _, p, _, _| p.line = NAN)),
        (F(Q::Time), Box::new(|_, _, _, s, _| s.t = INF)),
        (F(Q::Command), Box::new(|_, _, _, s, _| s.command[1] = NAN)),
        (
            F(Q::Geometry),
            Box::new(|_, _, _, s, _| s.geometry[0][1] = NAN),
        ),
        (
            Error::TooManyLines {
                given: 3,
                capacity: 2,
            },
            Box::new(|c, _, _, _, _| c.lines = 2),
        ),
        (
            Error::TooManyLines {
                given: MAX_LINES + 1,
                capacity: MAX_LINES,
            },
            Box::new(|c, _, _, _, _| c.lines = MAX_LINES + 1),
        ),
        (
            Error::CapacityTooLarge,
            Box::new(|c, _, _, _, _| c.delay_depth = usize::MAX),
        ),
    ];
    for (want, edit) in cases {
        assert_eq!(build(|c, m, p, s, l| edit(c, m, p, s, l)).err(), Some(want));
    }
    // An error says what it refuses.
    assert_eq!(
        Error::OutOfDomain(Quantity::Wavenumber(2)).to_string(),
        "Wavenumber(2) is outside its domain"
    );
}

/// A filter after a minute of the reference, and the next step's valid input.
fn running() -> (Filter, Input) {
    let mut run = Run::new(Scenario::reference(), Schedule::reference(), 23);
    run.play(60.0, |_, _| {});
    let t = run.filter.time() + 0.2;
    let angle = run.mount.advance(t);
    let r = run.mount.draw_covariance(run.scenario.sigma);
    let input = Input {
        t,
        command: run.mount.command(),
        angle,
        geometry: run.mount.g(),
        measurement: Some(run.mount.measure(r)),
        freeze: [false; 2],
    };
    (run.filter, input)
}

fn same(a: &Filter, b: &Filter) -> bool {
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    a.time() == b.time()
        && bits(a.mean()) == bits(b.mean())
        && bits(a.covariance()) == bits(b.covariance())
}

#[test]
fn a_step_refuses_an_invalid_input_and_leaves_the_filter_unchanged() {
    use Error::NotFinite as F;
    use Quantity as Q;
    let (filter, good) = running();
    let t0 = filter.time();
    let m = good.measurement.unwrap();
    let with = |r: [[f64; 2]; 2]| Input {
        measurement: Some(Measurement { covariance: r, ..m }),
        ..good
    };
    let cases: Vec<(Error, Input)> = vec![
        (F(Q::Time), Input { t: NAN, ..good }),
        (
            Error::TimeNotIncreasing {
                previous: t0,
                t: t0,
            },
            Input { t: t0, ..good },
        ),
        (
            Error::TimeNotIncreasing {
                previous: t0,
                t: t0 - 1.0,
            },
            Input {
                t: t0 - 1.0,
                ..good
            },
        ),
        (
            F(Q::Command),
            Input {
                command: [0.0, INF],
                ..good
            },
        ),
        (
            F(Q::AngleIncrement),
            Input {
                angle: [NAN, 0.0],
                ..good
            },
        ),
        (
            F(Q::Geometry),
            Input {
                geometry: [[1.0, 0.0], [INF, 1.0]],
                ..good
            },
        ),
        (
            F(Q::Geometry),
            Input {
                geometry: [[NAN; 2]; 2],
                ..good
            },
        ),
        (
            F(Q::Measurement),
            Input {
                measurement: Some(Measurement { z: [0.0, NAN], ..m }),
                ..good
            },
        ),
        (F(Q::MeasurementCovariance), with([[NAN, 0.0], [0.0, 1.0]])),
        (
            Error::CovarianceNotSymmetric,
            with([[1e-12, 1e-13], [2e-13, 1e-12]]),
        ),
        (
            Error::CovarianceNotPositiveDefinite,
            with([[0.0, 0.0], [0.0, 1e-12]]),
        ),
        (
            Error::CovarianceNotPositiveDefinite,
            with([[-1e-12, 0.0], [0.0, 1e-12]]),
        ),
        (
            Error::CovarianceNotPositiveDefinite,
            with([[1e-12, 1e-12], [1e-12, 1e-12]]),
        ),
        (
            Error::CovarianceNotPositiveDefinite,
            with([[1e-12, 2e-12], [2e-12, 1e-12]]),
        ),
        // Each finite, too large together: a step of 10³⁰⁰ s.
        (Error::Overflow, Input { t: 1e300, ..good }),
    ];
    for (want, input) in cases {
        let mut f = filter.clone();
        assert_eq!(f.step(&input), Err(want), "{input:?}");
        assert!(same(&f, &filter));
    }
    let mut f = filter.clone();
    assert!(f.step(&good).is_ok());
}

#[test]
fn a_prediction_refuses_an_invalid_plan() {
    use Error::NotFinite as F;
    use Quantity as Q;
    let (filter, good) = running();
    let t0 = filter.time();
    let p = Planned {
        t: t0 + 0.3,
        command: good.command,
        angle: good.angle,
        geometry: good.geometry,
    };
    let cases: Vec<(Error, Vec<Planned>)> = vec![
        (Error::EmptyPlan, vec![]),
        (
            Error::TimeNotIncreasing {
                previous: t0,
                t: t0,
            },
            vec![Planned { t: t0, ..p }],
        ),
        (
            Error::TimeNotIncreasing {
                previous: t0 + 0.3,
                t: t0 + 0.2,
            },
            vec![p, Planned { t: t0 + 0.2, ..p }],
        ),
        (F(Q::Time), vec![Planned { t: NAN, ..p }]),
        (
            F(Q::Command),
            vec![
                p,
                Planned {
                    t: t0 + 0.5,
                    command: [NAN, 0.0],
                    ..p
                },
            ],
        ),
        (
            F(Q::AngleIncrement),
            vec![Planned {
                angle: [0.0, INF],
                ..p
            }],
        ),
        (
            F(Q::Geometry),
            vec![Planned {
                geometry: [[1.0, NAN], [0.0, 1.0]],
                ..p
            }],
        ),
        (Error::Overflow, vec![Planned { t: 1e300, ..p }]),
    ];
    for (want, plan) in cases {
        assert_eq!(filter.predict(&plan), Err(want), "{plan:?}");
    }
    assert!(filter.predict(&[p]).is_ok());
}

#[test]
fn a_reconfiguration_refuses_an_invalid_model_and_changes_nothing() {
    let (mut filter, _) = running();
    let before = filter.clone();
    let scenario = Scenario::reference();
    let mut specs = scenario.specs();
    specs.push(LineSpec {
        axis: Axis::Two,
        k: -1.0,
        rate: 0.1,
        density: 0.0,
    });
    assert_eq!(
        filter.reconfigure(&scenario.model(&specs)),
        Err(Error::OutOfDomain(Quantity::Wavenumber(3)))
    );
    let model = Model {
        noise_density: 0.0,
        ..scenario.model(&specs[..3])
    };
    assert_eq!(
        filter.reconfigure(&model),
        Err(Error::OutOfDomain(Quantity::NoiseDensity))
    );
    assert!(same(&filter, &before));
    assert_eq!(filter.verdicts(), before.verdicts());
}

#[test]
fn a_change_of_command_refused_when_the_delay_is_full() {
    // Depth 1, delay 0.35 s on column ξ: a second change within 0.35 s finds the ring full.
    let scenario = Scenario {
        capacity: Capacity {
            lines: 4,
            delay_depth: 1,
        },
        ..Scenario::reference()
    };
    let specs = scenario.specs();
    let mut filter = Filter::new(
        scenario.capacity,
        &scenario.model(&specs),
        scenario.prior,
        start(),
    )
    .unwrap();
    let step = |t: f64, command: [f64; 2]| Input {
        t,
        command,
        angle: [0.0; 2],
        geometry: [[1.0, 0.0], [0.0, 1.0]],
        measurement: None,
        freeze: [false; 2],
    };
    assert!(filter.step(&step(0.1, [1e-5, 0.0])).is_ok());
    let before = filter.clone();
    assert_eq!(
        filter.step(&step(0.2, [2e-5, 0.0])),
        Err(Error::DelayFull {
            column: 0,
            depth: 1
        })
    );
    assert!(same(&filter, &before));
    // Once the first has arrived (0.1 + 0.35 s), there is room again.
    assert!(filter.step(&step(0.46, [2e-5, 0.0])).is_ok());
}
