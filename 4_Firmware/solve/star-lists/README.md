# The star lists of the trial E-0

**Date** : 2026-11-27
**Dernière révision** : 2026-11-27
**Statut** : actif — the four lists generated on an x86-64 PC (glibc 2.43); not compared with the card's database byte for byte
**Référencé par** : `4_Firmware/solve/README.md`, `4_Firmware/stardb/DATA-LICENCES.md`

The stars of the IMX296's two synthetic frames of the trial E-0 (2026-10-18), the inputs tetra3 was
measured on there, as text files. Their format is that of `cyclops-solve --list`:
[`../README.md`, "Star lists"](../README.md#star-lists). They are here for a solver that takes a list
of stars instead of a frame, so that it can be measured on the same inputs as tetra3. They decide
nothing between solvers.

| File | Frame | Stars |
|---|---|---|
| `imx296-orion.truth.txt` | the truth, Orion: 83.8 / −1.2, roll 0 | 218 |
| `imx296-orion.extraction.txt` | what the extraction finds in it | 197 |
| `imx296-crux.truth.txt` | the truth, the Southern Cross: 187.5 / −60, roll 180 | 269 |
| `imx296-crux.extraction.txt` | what the extraction finds in it | 245 |

Both frames are the monochrome IMX296's only mode, 1456 × 1088 `R10_CSI2P`, at the 16 mm lens's
field, 17.84°. They are the two pointings of `4_Firmware/ci/bench-data.sh` (`imx296-orion`,
`imx296-crux`), at the default rendering, without `--stars`, as E-0 made them
(`../README.md`, "Runs"). The database is `imx296-16mm`, band 16.06° to 19.62°, generated from
the pinned catalogue (`gaia-catalog` 0.1.2): 4 923 200 bytes, 21 421 stars, 177 731 patterns,

```
SHA-256 20bd4e7efec2993906f12f21ebfd96005f263337c41adb1492df5c5bac808b67
```

The database itself is not committed (`4_Firmware/image/README.md`), only these lists. The solve of
the two frames on that database gives `stars=197 matched=135` and `stars=245 matched=145`, the counts
E-0 measured on the card. The card's database has its SHA-256 in that image's `BUILD-INFO.txt`, which
is not in the repository: whether it equals this one has not been checked.

## Regenerate them

From `4_Firmware/`, with a clone of the repository and the network:

1. Generate the database by the procedure of [`../README.md`, "The database of the field"](../README.md#the-database-of-the-field).
   It writes `~/cyclops-db/imx296-16mm.t3db` and its record.
2. Check its SHA-256, then write the four lists over these and compare them:

```
sha256sum ~/cyclops-db/imx296-16mm.t3db   # 20bd4e7efec2993906f12f21ebfd96005f263337c41adb1492df5c5bac808b67
cargo build --locked --release -p cyclops-solve
solve="$PWD/target/release/cyclops-solve"
db=~/cyclops-db/imx296-16mm.t3db
lists="$PWD/solve/star-lists"
work="$(mktemp -d)"
mkdir -p "$work/orion" "$work/crux"
"$solve" synth --db "$db" --fov 17.84 --ra 83.8 --dec -1.2 --roll 0 --sensor imx296 --out-dir "$work/orion" --list "$lists/imx296-orion.truth.txt"
"$solve" solve --db "$db" --fov 17.84 --list "$lists/imx296-orion.extraction.txt" "$work"/orion/*.cyraw
"$solve" synth --db "$db" --fov 17.84 --ra 187.5 --dec -60 --roll 180 --sensor imx296 --out-dir "$work/crux" --list "$lists/imx296-crux.truth.txt"
"$solve" solve --db "$db" --fov 17.84 --list "$lists/imx296-crux.extraction.txt" "$work"/crux/*.cyraw
git diff --exit-code -- "$lists"   # no difference
```

Nothing in a list comes from the clock: a frame's file name holds the wall clock, but a list holds
neither the name nor the timestamp. On the PC that generated them, the commands gave the same four
files, byte for byte, twice in a release build and once in a debug build.

**What can vary is the database.** Its bytes depend on the machine that generates it, through the C
library's maths functions ([`../README.md`, "The database of the field"](../README.md#the-database-of-the-field);
`4_Firmware/stardb/README.md`, "Reproducibility"). A database whose SHA-256 is not the one above
gives lists whose header says so (`database_sha256`). Its stars may also lie off these lists' stars
in their last decimals, which can move a star across the image's edge or across the extraction's
threshold. Lists made from such a database are other lists: they are not committed in place of these.

## Licence

These lists are data derived from the star catalogue, as the databases are, and they carry the same
terms ([`../../stardb/DATA-LICENCES.md`](../../stardb/DATA-LICENCES.md), "The star lists"):

- **Gaia DR3**, under **CC BY-SA 3.0 IGO** (<https://creativecommons.org/licenses/by-sa/3.0/igo/>),
  with ESA/Gaia/DPAC's credit:

  > This work has made use of data from the European Space Agency (ESA) mission Gaia
  > (https://www.cosmos.esa.int/gaia), processed by the Gaia Data Processing and Analysis Consortium
  > (DPAC, https://www.cosmos.esa.int/web/gaia/dpac/consortium). Funding for the DPAC has been
  > provided by national institutions, in particular the institutions participating in the Gaia
  > Multilateral Agreement.

  Reference: Gaia Collaboration et al. (2023), A&A, 674, A1 (Gaia DR3).
- **Hipparcos 2**, for the brightest stars of the catalogue: the Orion lists hold two of its 70
  stars (the truth's magnitudes 1.6648 and 1.7275), the Southern Cross lists three (0.7352, 1.0453,
  1.2133), identified by their negative catalogue id in the database. They are under ESA's terms,
  **CC BY-NC 3.0 IGO** (<https://creativecommons.org/licenses/by-nc/3.0/igo/>), with ESA's credit (the
  Hipparcos mission, <https://www.cosmos.esa.int/web/hipparcos>). Reference: van Leeuwen, F. (2007),
  A&A, 474, 653. **They are not redistributable commercially as they are.**
