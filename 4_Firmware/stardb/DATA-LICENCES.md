# Data licences of the star catalogue and the plate-solving databases

**Date** : 2026-10-11
**Dernière révision** : 2026-11-27
**Statut** : actif
**Référencé par** : `CLAUDE.md`, `4_Firmware/deny.toml`, `4_Firmware/stardb/README.md`, `4_Firmware/stardb/src/catalog.rs`, `4_Firmware/solve/star-lists/README.md`

Cyclops's code is GPL-3.0-only, and every crate it builds with carries a GPLv3-compatible licence
(`4_Firmware/deny.toml`). The star catalogue is not code: it is **data**, distributed beside the
code under its own licences, and so is every plate-solving database generated from it — the test
database committed in `bases/` and the per-lens databases generated with `cyclops-stardb` — and
every star list written from a database (`cyclops-solve --list`, the lists committed in
`4_Firmware/solve/star-lists/`).

- [The catalogue](#the-catalogue)
- [The package's LICENSE, verbatim](#the-packages-license-verbatim)
- [Gaia DR3](#gaia-dr3)
- [Hipparcos 2](#hipparcos-2)
- [What it means for a database](#what-it-means-for-a-database)
- [The star lists](#the-star-lists)

## The catalogue

`gaia_merged.bin`, the one data file of the PyPI package **`gaia-catalog` 0.1.2** (by Steven
Michael), pinned by fingerprint in `src/catalog.rs`. 482 176 stars to magnitude about 10, from two
sources:

- **Gaia DR3** — every star with a positive `source_id`;
- **Hipparcos 2** — **70 stars** with a negative `source_id`, of magnitude −1.1 to 2.6: the
  brightest of the sky, which Gaia does not measure.

Cyclops uses the data file only, not the package's Python code.

## The package's LICENSE, verbatim

The `LICENSE` file of the `gaia-catalog` 0.1.2 source archive (SHA-256
`ef13382c378c3c239197aba3555f0b3fc164fdfae036f3448dd90ead54ac5673`), copied without a change. Its
MIT part covers the package's code; its data notices cover the catalogue.

```text
MIT License

Copyright (c) 2026 Steven Michael

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

=============================================================================
DATA NOTICES
=============================================================================

This package bundles star catalog data derived from the following sources.

-----------------------------------------------------------------------------
Gaia DR3 Star Catalog — https://www.cosmos.esa.int/gaia
-----------------------------------------------------------------------------

This work has made use of data from the European Space Agency (ESA) mission
Gaia (https://www.cosmos.esa.int/gaia), processed by the Gaia Data Processing
and Analysis Consortium (DPAC,
https://www.cosmos.esa.int/web/gaia/dpac/consortium). Funding for the DPAC
has been provided by national institutions, in particular the institutions
participating in the Gaia Multilateral Agreement.

Gaia DR3 data is licensed under the Creative Commons Attribution-ShareAlike
3.0 IGO License (CC BY-SA 3.0 IGO):
https://creativecommons.org/licenses/by-sa/3.0/igo/

Reference: Gaia Collaboration et al. (2023), A&A, 674, A1 (Gaia DR3)

-----------------------------------------------------------------------------
Hipparcos 2 Star Catalog — https://www.cosmos.esa.int/web/hipparcos
-----------------------------------------------------------------------------

This package includes data from the Hipparcos 2 catalog (van Leeuwen, 2007,
A&A, 474, 653). The Hipparcos catalog is provided by ESA and is freely
available for scientific use.
```

## Gaia DR3

**Licence**: Creative Commons Attribution-ShareAlike 3.0 IGO (CC BY-SA 3.0 IGO),
<https://creativecommons.org/licenses/by-sa/3.0/igo/>.

**Credit** (ESA/Gaia/DPAC), to be given with the data and with any database made from it:

> This work has made use of data from the European Space Agency (ESA) mission Gaia
> (https://www.cosmos.esa.int/gaia), processed by the Gaia Data Processing and Analysis Consortium
> (DPAC, https://www.cosmos.esa.int/web/gaia/dpac/consortium). Funding for the DPAC has been provided
> by national institutions, in particular the institutions participating in the Gaia Multilateral
> Agreement.

**Reference**: Gaia Collaboration et al. (2023), A&A, 674, A1 (Gaia DR3).

## Hipparcos 2

**Source**: the Hipparcos 2 catalogue, van Leeuwen, F. (2007), A&A, 474, 653.

**Credit**: ESA (the Hipparcos mission, <https://www.cosmos.esa.int/web/hipparcos>).

**Licence**: the package says "freely available for scientific use". ESA publishes Hipparcos under
**CC BY-NC 3.0 IGO** (<https://creativecommons.org/licenses/by-nc/3.0/igo/>): attribution, and a
**non-commercial** clause.

The project kept these 70 stars, with the ESA credit, as the rest of the amateur ecosystem does:
astrometry.net and Ekos use the same lineage of data. It is a decision of the project, and this
file is where it is written.

## What it means for a database

Every database generated from this catalogue keeps all of its stars brighter than its magnitude
limit, so it holds the 70 Hipparcos stars: the test database does
(`tests/test_base.rs`, `test_base_holds_the_70_hipparcos_stars`), and so does any per-lens database.
Such a database therefore:

- is derived from Gaia DR3 and is shared under **CC BY-SA 3.0 IGO**, with the Gaia credit and
  reference above;
- carries the Hipparcos data under ESA's terms, with the ESA credit: **it is not redistributable
  commercially as it is**. This consequence is accepted by the project's decision; lifting it would
  be a new decision.

## The star lists

A star list of `cyclops-solve` (`4_Firmware/solve/README.md`, "Star lists") is written from a
database. The truth gives the positions and the magnitudes of the database's stars in a frame. The
extraction gives what was extracted from a frame rendered from them. Both are derived from the
catalogue, as the database is, and they carry the same terms:

- they are derived from Gaia DR3 and are shared under **CC BY-SA 3.0 IGO**, with the Gaia credit
  and reference above;
- a list whose field holds one of the 70 Hipparcos stars carries Hipparcos data, under ESA's terms
  (**CC BY-NC 3.0 IGO**), with the ESA credit: **it is not redistributable commercially as it is**.

The four lists committed in `4_Firmware/solve/star-lists/`, those of the trial E-0's two IMX296
frames, are covered on both counts: each field holds Hipparcos stars (two in Orion's, three in the
Southern Cross's). They are covered as the test database is. Their `README.md` gives both credits
beside them.
