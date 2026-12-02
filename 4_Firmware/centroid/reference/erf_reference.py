#!/usr/bin/env python3
# SOURCE: cyclops — 4_Firmware/centroid/reference/erf_reference.py, the erf reference of the tests
# AUTHOR: engineer
# DATE: 2026-10-19
# STATUS: active
#
# Writes the reference values the unit test of cyclops-centroid's erf checks it against
# (4_Firmware/centroid/reference/erf_reference.txt): mpmath 1.3.0's erf at 50 significant digits,
# printed as the double nearest to it, in Python's shortest round-trip form, which Rust's
# `str::parse::<f64>` reads back exactly; each x is the double the crate is given.
#
# The points: a regular grid of 0 to 7 by 1/256 (both signs), the neighbourhood of the switch from
# the series to the continued fraction (2.5) and of the saturation (6), and a few tiny and huge
# arguments.
#
# Reproduce it, from the repository's root (a few seconds):
#   python3 -m venv /tmp/mp && /tmp/mp/bin/pip install mpmath==1.3.0
#   /tmp/mp/bin/python 4_Firmware/centroid/reference/erf_reference.py \
#       > 4_Firmware/centroid/reference/erf_reference.txt
# (mpmath-1.3.0-py3-none-any.whl, SHA-256
# a0b2b9fe80bbcd81a6647ff13108738cfb482d481d826cc0e02f5b35e5c88d2c.)

import mpmath as mp

mp.mp.dps = 50


def points():
    xs = [i / 256 for i in range(0, 7 * 256 + 1)]
    for s in (2.5, 6.0):
        xs += [s + k * 1e-9 for k in range(-3, 4)]
        xs += [s + k * 1e-3 for k in range(-5, 6)]
    xs += [1e-300, 1e-20, 1e-8, 1e-3, 10.0, 26.0, 1e10, 1e300]
    xs = sorted(set(xs))
    return xs + [-x for x in xs if x > 0]


def main():
    print("# The erf reference of cyclops-centroid's tests: written by reference/erf_reference.py")
    print("# (mpmath 1.3.0, 50 digits). Do not edit: regenerate (the command is in the script).")
    print("# <x> <erf(x)>")
    for x in points():
        print(repr(x), repr(float(mp.erf(mp.mpf(x)))))


if __name__ == "__main__":
    main()
