# camview-bench — the live camera view (a bench tool)

**Date** : 2026-10-17
**Dernière révision** : 2026-11-14
**Statut** : actif — **a bench tool, throwaway**: built and checked in the hand controller's image's build; the resolution, the alt-az and the saving (#403) proven on a PC against a fake `cam`, not tried on the card yet; E-2's camera process and the webapp's focusing slice replace it
**Référencé par** : `4_Firmware/Cargo.toml`, `4_Firmware/image/README.md`, `4_Firmware/image/br2-external/package/camview-bench/`

A web page, on TCP port **808** of the hand controller's image (`http://cyclops-shc.local:808/`,
announced by avahi), that shows what the camera sees, **about once a second, by itself**: for the
bench and the focusing of the lens; **where the camera points** — the frames solved by
`cyclops-solve`, the centre's right ascension and declination, and its azimuth and height; and
**the frames saved** on demand, for the measurements to come (PHD2 and Ekos compared, off line).
Started at boot by `/etc/init.d/S60camview-bench`, after the ISP (`S20isp`). No authentication. It
touches nothing of the product, and **leaves in one block**: its files are this crate and
`image/br2-external/package/camview-bench/`; its anchors elsewhere are listed in the header of
`src/main.rs`.

## What the page shows

- the frame, **full field** (binned 2 × 2, 728 × 544) or **the centre at 1:1** (480 × 360 pixels
  of the sensor), one button to switch;
- the contrast **stretched** on the 8 high bits of each pixel, between the percentiles 0.5 and
  99.5 of the area shown;
- **the age of the last frame**, in red beyond 3 s: the stream is cut; with no frame, why (`cam`'s
  last line: no camera, a camera in error);
- **the sharpness of the centre**: Brenner's gradient, the mean of `(I(x+2) − I(x))²` on the
  10-bit values of the sensor, not on the stretched image; with **the best since the start** — or
  since the exposure or gain changed (a sharpness at another exposure does not compare), or since
  « reset best » — and the ratio of the two;
- the exposure and the gain, which the page can change: applied at once, **until the service
  restarts**. The defaults are in `/etc/default/camview-bench` (30 000 µs, gain 3.55, indoors by
  day); changed there, `/etc/init.d/S60camview-bench restart`;
- **the resolution** (#403): the last frame solved by `cyclops-solve` — the right ascension and
  the declination of the centre (J2000, in hours and degrees, and in decimal degrees), the roll
  (the position angle of the image's up, from North through East), the field — with **its frame,
  its age**, its time (extraction and solve) and the stars extracted; or, when tetra3 fails,
  **why** (`too few stars to solve (3 extracted)`, `time bound reached…`, `no match`…), in red.
  The view never waits for it: a slow resolution leaves the last one shown, its age growing (in
  orange beyond 5 s). Without a database (`--db`), the page says there is no resolution;
- **the azimuth and the height** of the solved centre — from the North through the East; the
  height **with the refraction**, where the camera physically points — at the solved frame's UTC
  time, from the site; or which of the two is missing, **the time** or **the site**;
- **the UTC time** and where it comes from: when it opens, **the page sends the browser's time**
  (the iPad's) to the Pi, which **sets its clock** with it if they disagree by more than 2 s (no
  NTP in the field; `--set-clock`, in the image's defaults) — or, if it cannot set it, keeps the
  browser's time beside its clock and dates the frames with it all the same; the page sends it
  again while the Pi says it has none (a restart of the program);
- **the site**, latitude and longitude in degrees (north and east positive, west negative),
  entered once in its form and **kept on the card** (`/data/camview/site.txt`), for every browser
  and across restarts. The browser's geolocation is not used: Safari refuses it to a page in plain
  HTTP;
- **the two buttons of the saving**, below, the count of frames saved, the free space and the
  floor, and what the last saving did (in red when it was refused).

## The two buttons: « save » and « continuous »

- **« save »** writes **the frame shown**, raw, with its sidecar. The frame is taken from the few
  kept in memory (4 seconds); one gone already is refused, said on the page.
- **« continuous »**, **off at the start**, saves **every frame** while it is on: the button is
  red, « continuous: ON », and the page counts the frames saved since it was turned on (and the
  frames missed, if the card was too slow to keep up: none expected at one frame a second). Pressed
  again, it stops.

**The floor**: a frame is written only if the filesystem of `/data/camview` keeps **100 MB free**
once it is (`--floor-mb`). Below, the saving is **refused**, the continuous mode **turns itself
off**, and the page says it, in red (`NOT SAVED: … MB free, under the floor of 100.0 MB…`). So is
any other failure of a saving. If `/data` is not a partition of its own, the frames go to the
filesystem that holds it (the root filesystem), under the same floor.

## Where the frames go, and in what format

In **`/data/camview/`**, made at the first saving, two files per frame:

- **`<W>x<H>-<bits>bit-f<NNN>-t<timestamp>.cyraw`** — the frame, **`cyclops-capture`'s `.cyraw`**
  (`../capture/FORMAT.md`): a text header, then the bytes exactly as `cam` wrote them (the IMX296:
  1456 × 1088, `R10_CSI2P`, 1824 bytes a line, 2 MB). `NNN` is the sensor's frame sequence (it
  starts again with each start of `cam`), the timestamp the sensor's, in ns. The header carries the
  **applied exposure and gain** and the **sensor's timestamp** as `cam --metadata` reports them for
  that frame, the requested ones beside them; what `cam` does not report is written as asked (the
  analogue crop: the full frame, the IMX296's only mode) and named in the sidecar. `cyclops-solve`
  reads it as it is.
- **the same name with `.txt`**, its sidecar, `key=value` lines: how it was saved (`button` or
  `continuous`), the applied and requested settings and where the applied come from, the sensor's
  date, **the UTC date** (`utc`, when the time is known: the instant the program read the frame,
  within a second of its exposure) and where it comes from, the site, **the resolution** shown when
  it was saved — `solution_of=this frame`, or the newest solved frame, named, when that frame is
  not solved yet — with `solution_ra_deg`, `solution_dec_deg`, `solution_roll_deg`… or its
  failure, the **azimuth and height** (`az_deg`, `alt_deg`, `alt_geometric_deg`), and `assumed`,
  the header's fields not from the camera.

**A saved frame solves again off line**, to the solution the page showed (the same library, the
same defaults, the same bytes): on the Pi, or on a PC with the same database
(`../solve/README.md`, "The database of the field"), from `4_Firmware/`:

```
cyclops-solve solve --db /usr/share/cyclops/db/imx296-16mm.t3db --fov 17.84 /data/camview/<frame>.cyraw
```

## Getting them back

- **Over ssh**, the card running (its `ssh` access: `../image/README.md`), from the PC:

  ```
  ssh root@cyclops-shc.local 'cd /data && tar cf - camview' | tar xf -
  ```

  or `scp -O -r root@cyclops-shc.local:/data/camview .` — `-O`, the legacy protocol: the card's
  dropbear has no SFTP server, which recent OpenSSH `scp` uses by default.
- **The card read on a PC**: the card out of the Pi (power off first), its partitions mounted by a
  Linux PC — the frames in `camview/` of the partition mounted at `/data`, or in `data/camview/` of
  the root filesystem (ext4) when the image has no separate data partition.

Then free the space on the card: `rm /data/camview/*bit-f*` removes the frames and their
sidecars, and keeps the site (`site.txt`).

## How it runs

It runs Raspberry Pi's `cam` (`/usr/bin/cam`, the image's libcamera) as a child, **with
`--metadata`**: the IMX296's raw
stream (1456 × 1088, `R10_CSI2P`), a capture script that turns the auto-exposure off, sets the
exposure and the gain, and **bounds the sensor to one frame a second** (`FrameDurationLimits`, both
bounds at 1 000 000 µs) — not by dropping frames: unbounded, the sensor gives 15 frames a second and
the Pi fell over writing them. `cam` writes each frame to `/dev/shm/camview-bench/` (RAM); the
program reads the newest whole frame, deletes the older ones (two frames at most there), and keeps
its two views and its sharpness for the page, and the frame itself, raw, with the four before it,
for the solver and the saving. `cam`'s standard output gives, frame by frame, the exposure, the gain
and the sensor's timestamp it was taken with (`src/camlog.rs`); a `cam` that refuses
`--metadata` is started again without it (and the frames saved then carry the requested settings,
said in their sidecar). A guard stays behind the bound: a sensor that gives
more than 3 frames a second is stopped, and tried again a minute later. `cam` is started again
whenever it ends (no camera: every 5 s to 60 s), or when it gives no frame for 20 s.

**The resolution** runs on a thread of its own: `cyclops-solve`'s library as it is — its default
parameters, one thread (`--solve-threads`), the database and the field of the defaults file
(`--db /usr/share/cyclops/db/imx296-16mm.t3db --fov 17.84`, the IMX296 behind the 16 mm), checked
against its record at the start. **It takes the newest frame each time the previous resolution
ends**: at one frame a second, every frame if the Pi solves within the second, else every second
or third — the page names the frame solved, so the cadence reads there. The Pi's times on the
IMX296's frames are not measured yet (`../solve/README.md`, "On the Pi"); on a PC, 0.4 s per frame
unoptimised, about 15 ms optimised. **The saving** writes on the thread of the page's request
(« save ») or on a thread of its own (« continuous »). Neither ever holds the capture's loop: they
take the frames it keeps in memory and leave it.

**The alt-az** (`src/sky.rs`): the J2000 centre precessed to the date (Meeus, *Astronomical
Algorithms*, 21.3), the mean sidereal time at Greenwich (12.4) with the site's longitude, the
horizontal coordinates (13.5, 13.6), the refraction added (Sæmundsson, 16.4, at 1010 hPa and
10 °C). The nutation and the aberration are left out (under 0.01° together): the tests hold it to
Meeus's and Duffett-Smith's worked examples and to astropy, within 0.01°.

**The camera serves one process at a time**: `/etc/init.d/S60camview-bench stop` stops the
supervisor, the program and its `cam`, and waits for the camera to be free; the procedures on the
card (`capture/README.md`, `solve/README.md`) stop it, and start it again after. At its start the
program kills a `cam` an earlier run of its own left behind.

Journal: syslog, tags `camview-bench` (the program: `cam`'s start, its first lines, its end and
why, the first frame — not a line per frame) and `camview-run` (its supervisor).

## Its tests

`cargo test --locked -p cyclops-camview-bench`, in the suite: the unpacking of `R10_CSI2P`, the
centre, the stretch, Brenner, the views, the BMP, the frames directory, the capture script
(`tests/analysis.rs`); `cam`'s lines read, the header of a saved frame with and without them and
read back, the floor, the browser's time against the Pi's clock, the site kept
(`tests/saving.rs`); the alt-az against Meeus's examples 12.a, 12.b, 21.b and 13.b, Duffett-Smith's
§ 12 and § 25, and astropy 8.0.2 on four stars, within 0.01° (`tests/sky.rs`); the program whole
against a fake `cam` — the page, the status, the views, new settings, no camera, an unbounded
sensor, a `cam` left behind, a `cam` without `--metadata`; a synthetic sky of the test database
(`cyclops-solve synth`'s, the IMX296's frame) solved on the page, the alt-az once the time and the
site are given, the frame saved and **solved again off line to the same solution**, the continuous
mode saving every frame and stopping, the site kept across a restart; the floor refusing a saving
and turning the continuous mode off; a frame tetra3 cannot solve, its failure's kind and reason on
the page and in the sidecar; a resolution slower than the frames, the view going on meanwhile, new
frames shown (`tests/service.rs`; how fresh, and how many a second, is not judged: the CI judges the
code, not the machine's speed). Three options are there for the tests only, inert on the
card: `--free-bytes-from` (the free space read from a file: the runner's filesystem is shared),
`--solve-pause-ms` (each resolution held longer: slower than the frames on any machine) and
`--no-time-bound` (no time bound on a resolution: no verdict of the tests depends on the machine's
speed; on the card, `cyclops-solve`'s 5 s). The start-up and the program built for
the card are checked by the image's build (`package/camview-bench/check.sh --image`, from
`ci/image-shc.sh`): the image's defaults (the database there, the floor, `--set-clock`) and a
frame saved under qemu.

**Not proven before the card**: Raspberry Pi's `cam` and its `--metadata` lines as this program
reads them (the fake `cam` prints them as libcamera's `cam` source does; if they are not read, the
frames are saved with the requested settings, said in their sidecar); the clock set on the card;
the times of the resolution and of the saving on the Pi Zero 2 W, and so the cadence of the
resolution; real skies. The image's step for that night: `../image/README.md`, "What the human
checks on the card", 9.
