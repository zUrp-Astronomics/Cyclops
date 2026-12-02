# The `.cyraw` frame file

**Date** : 2026-10-11
**Dernière révision** : 2026-10-15
**Statut** : actif — format version 1, written by `cyclops-capture`
**Référencé par** : `4_Firmware/capture/README.md`, `4_Firmware/capture/src/frame_file.rs`, `4_Firmware/solve/README.md`

One captured frame per file: a short text header, then the raw bytes exactly as libcamera delivered
them. The header is readable with `head` on any machine; the data follows it with no conversion.

The writer and the reference reader are `src/frame_file.rs`. The test
`header_is_the_documented_text` in `tests/frame_file.rs` holds an example header byte for byte.

## Layout

```
CYCLOPS-RAW 1\n          first line: format and version
key=value\n              one line per key, every key exactly once, in the order below
...
\n                       an empty line ends the header
<data_bytes bytes>       the raw frame; the file ends exactly there
```

- The header is UTF-8 text, `\n` line ends, at most 4096 bytes.
- A reader must refuse a file with another first line, an unknown key, a missing or repeated key,
  or data that is not exactly `data_bytes` long. `src/frame_file.rs` does.
- Files are named `<W>x<H>-<bits>bit-f<NNN>-t<sensor_timestamp_ns>.cyraw`, and are written to a
  `.part` file renamed once complete: a `.cyraw` file is never a truncated frame.

## Keys

| Key | Meaning | Source |
|---|---|---|
| `camera_model` | camera model: `imx477` for the HQ camera, `imx296` for InnoMaker's monochrome IMX296 (and for the colour Global Shutter camera: the name does not say which) | libcamera `properties::Model` |
| `camera_id` | the sensor's path in the device tree | libcamera camera id |
| `libcamera_version` | version of the libcamera the program ran against | `CameraManager::version()` |
| `frame_index` | rank of the frame in its run, from 0 | the program |
| `frame_sequence` | frame counter of the sensor: a gap between consecutive frames means frames were dropped | frame buffer metadata, `sequence` |
| `sensor_timestamp_ns` | start of exposure of the first line, in ns of `CLOCK_BOOTTIME` | request metadata, `SensorTimestamp` |
| `pixel_format` | libcamera name of the data's pixel format: `SRGGB12_CSI2P` (IMX477, Bayer), `R10_CSI2P` (monochrome IMX296). It, not `camera_model`, says what the data holds | raw stream configuration |
| `width`, `height` | size of the data, in pixels | raw stream configuration |
| `stride` | bytes from the start of one line to the start of the next | raw stream configuration |
| `data_bytes` | length of the data, at least `stride × height` | frame buffer metadata, `bytesused` |
| `requested_mode` | sensor mode asked for, `WxH:BITS`: `full` and `bin2x2` written as the mode they name on the sensor | the command line and the sensor |
| `requested_binning` | binning the requested mode should apply, `XxY`, or `none` when not known | the command line (`full`, `bin2x2`, resolved for the sensor) |
| `requested_exposure_us` | exposure asked for, µs | the command line |
| `requested_analogue_gain` | analogue gain asked for | the command line |
| `applied_mode` | sensor mode in force, `WxH:BITS` | raw stream size and pixel format bit depth, once configured |
| `applied_analog_crop` | part of the pixel array read out, `X,Y,WxH` | libcamera `properties::ScalerCropMaximum`, once configured |
| `applied_binning` | `applied_analog_crop` size ÷ `applied_mode` size, `XxY`, or `none` when not a whole number | derived |
| `applied_exposure_us` | exposure the frame was taken with, µs | request metadata, `ExposureTime` |
| `applied_analogue_gain` | analogue gain the frame was taken with | request metadata, `AnalogueGain` |

Gains are written with the fewest digits that read back as the same 32-bit float.

## Reading the data on a PC

The IMX477 data is Bayer RGGB (`SRGGB…`; the order follows the sensor's flips). With
`SRGGB12_CSI2P` (the 12-bit modes), each line holds `width` pixels packed in CSI-2 fashion, two
pixels in three bytes, then padding up to `stride`:

```
byte 0 = P0 bits 11..4
byte 1 = P1 bits 11..4
byte 2 = P1 bits 3..0 << 4 | P0 bits 3..0
```

In Python, for instance:

```python
import numpy as np

def read_cyraw(path):
    raw = open(path, "rb").read()
    end = raw.index(b"\n\n")
    lines = raw[:end].decode().split("\n")
    assert lines[0] == "CYCLOPS-RAW 1"
    header = dict(line.split("=", 1) for line in lines[1:])
    data = np.frombuffer(raw[end + 2:], dtype=np.uint8)
    assert data.size == int(header["data_bytes"])
    return header, data

def unpack_csi2p12(header, data):
    w, h, stride = (int(header[k]) for k in ("width", "height", "stride"))
    rows = data[: stride * h].reshape(h, stride)[:, : w * 3 // 2].astype(np.uint16)
    b0, b1, b2 = rows[:, 0::3], rows[:, 1::3], rows[:, 2::3]
    image = np.empty((h, w), dtype=np.uint16)
    image[:, 0::2] = (b0 << 4) | (b2 & 0x0F)
    image[:, 1::2] = (b1 << 4) | (b2 >> 4)
    return image  # 12-bit values, 0..4095
```

`SRGGB10_CSI2P` (10-bit modes) packs four pixels in five bytes: four bytes of bits 9..2, then one
byte of the four pairs of bits 1..0, pixel 0 in the low bits.

### A monochrome frame

The monochrome IMX296 has no colour filter: its data is `R10_CSI2P`, one grey value per pixel,
10 bits, packed exactly as `SRGGB10_CSI2P` above — four pixels in five bytes, then padding up to
`stride`. Unpacked, the image is the frame, `width × height` values from 0 to 1023, with no mosaic
to undo (`R12_CSI2P`, the 12-bit kin, packs as `SRGGB12_CSI2P`). With `read_cyraw` above:

```python
def unpack_csi2p10(header, data):
    w, h, stride = (int(header[k]) for k in ("width", "height", "stride"))
    groups = (w + 3) // 4
    rows = data[: stride * h].reshape(h, stride)[:, : groups * 5].astype(np.uint16)
    rows = rows.reshape(h, groups, 5)
    low = rows[:, :, 4]
    image = np.empty((h, groups * 4), dtype=np.uint16)
    for i in range(4):
        image[:, i::4] = (rows[:, :, i] << 2) | ((low >> (2 * i)) & 0x03)
    return image[:, :w]  # 10-bit values, 0..1023

header, data = read_cyraw("1456x1088-10bit-f000-t….cyraw")
assert header["pixel_format"] == "R10_CSI2P"
image = unpack_csi2p10(header, data)  # 1088 rows of 1456 grey values
```

The same function unpacks a 10-bit Bayer frame (`SRGGB10_CSI2P`) into its mosaic.
