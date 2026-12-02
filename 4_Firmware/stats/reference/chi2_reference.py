#!/usr/bin/env python3
# SOURCE: cyclops — 4_Firmware/stats/reference/chi2_reference.py, the χ² reference of the tests
# AUTHOR: engineer
# DATE: 2026-10-19
# STATUS: active
#
# Writes the reference values the tests of cyclops-stats check its χ² against
# (4_Firmware/stats/tests/chi2_reference.txt), computed by mpmath 1.3.0 at 90 significant digits,
# an algorithm independent of the crate's:
# - P(k/2, x/2) = (x/2)^(k/2)·e^(−x/2)/Γ(k/2+1) · ₁F₁(1; k/2+1; x/2), mpmath's hypergeometric
#   series; Q = 1 − P at 90 digits, or mpmath's upper incomplete gamma where Q < 10⁻⁶⁰;
# - the quantile, by 300 bisections of that P (or Q, on the upper side) at 90 digits.
# Each value is printed as the double nearest to it, in Python's shortest round-trip form, which
# Rust's `str::parse::<f64>` reads back exactly; each x and p is the double the crate is given.
#
# Reproduce it, from the repository's root (about a minute):
#   python3 -m venv /tmp/mp && /tmp/mp/bin/pip install mpmath==1.3.0
#   /tmp/mp/bin/python 4_Firmware/stats/reference/chi2_reference.py \
#       > 4_Firmware/stats/tests/chi2_reference.txt
# (mpmath-1.3.0-py3-none-any.whl, SHA-256
# a0b2b9fe80bbcd81a6647ff13108738cfb482d481d826cc0e02f5b35e5c88d2c.)

import math

import mpmath as mp

mp.mp.dps = 90

DOFS = [1, 2, 3, 4, 5, 10, 29, 30, 31, 50, 100, 101, 300, 1000, 3000, 10000, 12000, 20000,
        50000, 100000]
PROBABILITIES = [1e-12, 1e-6, 0.001, 0.01, 0.025, 0.05, 0.1, 0.5, 0.9, 0.95, 0.975, 0.99,
                 0.999, 1 - 1e-6, 1 - 1e-12]
QUANTILE_DOFS = [1, 2, 3, 5, 10, 30, 31, 100, 1000, 10000, 20000, 100000]


def tails(k, x):
    a = mp.mpf(k) / 2
    y = mp.mpf(x) / 2
    p = mp.power(y, a) * mp.exp(-y) / mp.gamma(a + 1) * mp.hyp1f1(1, a + 1, y, maxterms=10**8)
    q = 1 - p
    if q < mp.mpf(10) ** -60:
        q = mp.gammainc(a, y, mp.inf, regularized=True)
    return p, q


def quantile(k, p):
    p = mp.mpf(p)
    lower = p <= mp.mpf("0.5")
    target = p if lower else 1 - p

    def below(x):
        low, high = tails(k, x)
        return low < target if lower else high > target

    lo, hi = mp.mpf(0), mp.mpf(k)
    while below(hi):
        lo, hi = hi, 2 * hi
    for _ in range(300):
        mid = (lo + hi) / 2
        if below(mid):
            lo = mid
        else:
            hi = mid
    return (lo + hi) / 2


def arguments(k):
    s = math.sqrt(2 * k)
    xs = [k * f for f in (1e-6, 1e-3, 0.01, 0.1, 0.5, 0.9, 0.99, 1, 1.01, 1.1, 1.5, 2, 3)]
    xs += [k + z * s for z in (-6, -3, -2, -1, -0.1, 0, 0.1, 1, 2, 3, 6, 10, 20)]
    # Around the switch from the series to the continued fraction, at y = a + 1.
    xs += [k + 2 - 1e-9, k + 2 + 1e-9]
    if k <= 2:
        xs.append(1e-310)  # subnormal: a/y overflows
    return [x for x in xs if x > 0]


def main():
    print("# The χ² reference of cyclops-stats's tests: written by reference/chi2_reference.py")
    print("# (mpmath 1.3.0, 90 digits). Do not edit: regenerate (the command is in the script).")
    print("# cdf <dof> <x> <P(X <= x)> <P(X > x)>")
    print("# quantile <dof> <p> <x such that P(X <= x) = p>")
    for k in DOFS:
        for x in arguments(k):
            p, q = tails(k, x)
            print(f"cdf {k} {x!r} {float(p)!r} {float(q)!r}")
    for k in QUANTILE_DOFS:
        for p in PROBABILITIES:
            print(f"quantile {k} {p!r} {float(quantile(k, p))!r}")


if __name__ == "__main__":
    main()
