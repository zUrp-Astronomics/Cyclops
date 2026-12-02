// SOURCE: cyclops — 4_Firmware/law/tests/invalid.rs, the invalid inputs are refused, typed
// AUTHOR: engineer
// DATE: 2026-10-19
// STATUS: active

//! Every invalid input is refused by a typed error, never a panic, and a refused call leaves the
//! law as it was: the next call gives what it would have given without the refusal.

// The two axes are indexed together across several arrays: a range reads plainer than zips.
#![allow(clippy::needless_range_loop)]

mod common;

use common::*;
use cyclops_law::{Bounds, Error, Field, Input, Law, Outcome};

const BAD: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

fn bounds() -> Bounds {
    Bounds {
        value: VALUE,
        step: [0.5 * ARCSEC, 0.5 * ARCSEC],
        period: 1.0,
    }
}

fn input() -> Input {
    Input {
        date: 10.0,
        deviation: [3.0 * ARCSEC, -ARCSEC],
        drift: [0.4 * ARCSEC, -0.2 * ARCSEC],
        periodic: [1.0 * ARCSEC, 0.5 * ARCSEC],
        confidence: 0.5,
        response: eq_response(40.0_f64.to_radians()),
        time_constant: 2.0,
        dead_zone: 1.0 * ARCSEC,
    }
}

/// A law that has commanded once, at 0 s.
fn law() -> Law {
    let mut law = Law::new(bounds()).unwrap();
    law.step(&Input {
        date: 0.0,
        ..input()
    })
    .unwrap();
    law
}

/// The call is refused with `error`, and the law is left exactly as it was: equal, and its next
/// valid call gives the same outcome as a copy that never saw the refusal.
fn refused(x: Input, error: Error) {
    let mut law = law();
    let before = law;
    assert_eq!(law.step(&x), Err(error), "{x:?}");
    assert_eq!(law, before);
    let mut untouched = before;
    assert_eq!(law.step(&input()), untouched.step(&input()));
}

/// Bounds of value or of step not finite, null or negative, a period not finite, null or
/// negative, are refused; so is an initial command not finite or beyond the bound of value
/// (from which the two bounds could not both hold). The edges are accepted: an initial command
/// at ±value exactly, the smallest positive bounds and period.
#[test]
fn bounds_out_of_their_domain_are_refused() {
    for bad in BAD.into_iter().chain([0.0, -0.0, -1e-6]) {
        for j in 0..2 {
            let mut b = bounds();
            b.value[j] = bad;
            assert_eq!(Law::new(b), Err(Error::ValueBoundOutOfDomain));
            let mut b = bounds();
            b.step[j] = bad;
            assert_eq!(Law::new(b), Err(Error::StepBoundOutOfDomain));
        }
        let mut b = bounds();
        b.period = bad;
        assert_eq!(Law::new(b), Err(Error::PeriodOutOfDomain));
    }
    for j in 0..2 {
        for bad in BAD
            .into_iter()
            .chain([VALUE[j].next_up(), -VALUE[j].next_up()])
        {
            let mut initial = [0.0, 0.0];
            initial[j] = bad;
            assert_eq!(
                Law::from_command(bounds(), initial),
                Err(Error::InitialCommandOutOfBounds)
            );
        }
    }
    assert!(Law::from_command(bounds(), [VALUE[0], -VALUE[1]]).is_ok());
    let tiny = f64::MIN_POSITIVE * f64::EPSILON;
    assert!(
        Law::new(Bounds {
            value: [tiny, tiny],
            step: [tiny, tiny],
            period: tiny,
        })
        .is_ok()
    );
}

/// NaN and ±∞ in the date, ê, d̂, v̂_PE and M̂ are refused with the field named.
#[test]
fn inputs_not_finite_are_refused() {
    for bad in BAD {
        refused(
            Input {
                date: bad,
                ..input()
            },
            Error::NotFinite { field: Field::Date },
        );
        for j in 0..2 {
            let mut x = input();
            x.deviation[j] = bad;
            refused(
                x,
                Error::NotFinite {
                    field: Field::Deviation,
                },
            );
            let mut x = input();
            x.drift[j] = bad;
            refused(
                x,
                Error::NotFinite {
                    field: Field::Drift,
                },
            );
            let mut x = input();
            x.periodic[j] = bad;
            refused(
                x,
                Error::NotFinite {
                    field: Field::Periodic,
                },
            );
            let mut x = input();
            x.response[j][1 - j] = bad;
            refused(
                x,
                Error::NotFinite {
                    field: Field::Response,
                },
            );
        }
    }
}

/// c outside [0, 1] (and NaN, ±∞), T_c not finite or ≤ 0, a width of the dead zone not finite
/// or negative are refused; the edges c = 0 and c = 1, the width 0 are accepted.
#[test]
fn parameters_out_of_their_domain_are_refused() {
    for c in BAD.into_iter().chain([-1e-300, 1.0f64.next_up(), 2.0]) {
        refused(
            Input {
                confidence: c,
                ..input()
            },
            Error::ConfidenceOutOfDomain,
        );
    }
    for t in BAD.into_iter().chain([0.0, -0.0, -2.0]) {
        refused(
            Input {
                time_constant: t,
                ..input()
            },
            Error::TimeConstantOutOfDomain,
        );
    }
    for w in BAD.into_iter().chain([-1e-300, -1.0]) {
        refused(
            Input {
                dead_zone: w,
                ..input()
            },
            Error::DeadZoneOutOfDomain,
        );
    }
    for x in [
        Input {
            confidence: 0.0,
            ..input()
        },
        Input {
            confidence: 1.0,
            ..input()
        },
        Input {
            dead_zone: 0.0,
            ..input()
        },
    ] {
        assert!(matches!(law().step(&x), Ok(Outcome::Command(_))));
    }
}

/// A date earlier than the last command's is refused; and what overflows — the bracket (the
/// smallest positive T_c, 5·10⁻³²⁴ s, under 3″), `M̂⁻¹·bracket` (a M̂ of 10⁻³⁰⁰ under a finite bracket of 10³⁰ rad/s), the
/// next date (a date of 10³⁰⁸ s and a period of 10³⁰⁸ s) — is refused as not representable,
/// never saturated on a NaN.
#[test]
fn dates_going_back_and_overflows_are_refused() {
    refused(
        Input {
            date: -1.0,
            ..input()
        },
        Error::DateNotIncreasing {
            previous: 0.0,
            date: -1.0,
        },
    );
    refused(
        Input {
            time_constant: f64::from_bits(1),
            ..input()
        },
        Error::NotRepresentable,
    );
    refused(
        Input {
            drift: [1e30, 0.0],
            response: [[1e-300, 0.0], [0.0, 1e-300]],
            ..input()
        },
        Error::NotRepresentable,
    );
    let mut law = Law::new(Bounds {
        period: 1e308,
        ..bounds()
    })
    .unwrap();
    assert_eq!(
        law.step(&Input {
            date: 1e308,
            ..input()
        }),
        Err(Error::NotRepresentable)
    );
    assert_eq!(law.last(), ([0.0, 0.0], None));
}

/// Every error says why, in words, each its own.
#[test]
fn every_error_says_why() {
    let all = [
        Error::ValueBoundOutOfDomain,
        Error::StepBoundOutOfDomain,
        Error::PeriodOutOfDomain,
        Error::InitialCommandOutOfBounds,
        Error::NotFinite { field: Field::Date },
        Error::NotFinite {
            field: Field::Deviation,
        },
        Error::NotFinite {
            field: Field::Drift,
        },
        Error::NotFinite {
            field: Field::Periodic,
        },
        Error::NotFinite {
            field: Field::Response,
        },
        Error::ConfidenceOutOfDomain,
        Error::TimeConstantOutOfDomain,
        Error::DeadZoneOutOfDomain,
        Error::NotInvertible,
        Error::DateNotIncreasing {
            previous: 1.0,
            date: 0.5,
        },
        Error::NotRepresentable,
    ];
    let texts: Vec<String> = all.iter().map(|e| e.to_string()).collect();
    for (i, t) in texts.iter().enumerate() {
        assert!(t.len() > 10, "{t}");
        assert!(texts[..i].iter().all(|u| u != t), "twice: {t}");
    }
}
