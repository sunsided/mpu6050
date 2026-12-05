# The Digital Motion Processor (DMP) of the MPU-6050 and MPU-6000

Research notes for `mpu6050-ng`. Written 2026-12-05. Every claim has a source in the list at the end ([S1] and so on).
Source links are pinned to the commit that was read. "Unverified" marks a claim that I could not check against a
primary source or on hardware.

## Summary

- **Can we upload our own fusion firmware? Technically, probably yes. In practice, not yet.** The DMP runs whatever
  bytes the host writes into its volatile RAM, from an entry point that the host sets. InvenSense never published the
  instruction set. Its software license forbids reverse engineering of its binaries [S10 §4.2(b)]. One project
  claims to have decoded the ISA on silicon, with an assembler, a compiler and custom programs running on a real
  MPU-6050 [S16, S17]. That project is two months old, has one author, has no license file, and nobody has
  reproduced its results. I did not test it on hardware. A custom firmware is a research project, not a driver
  feature.
- **Loading** uses `BANK_SEL` 0x6D, `MEM_START_ADDR` 0x6E, `MEM_R_W` 0x6F and `PRGM_START_H/L` 0x70/0x71. The banks
  are 256 bytes. The stock Motion Driver 6.12 image is 3062 bytes. It loads at address 0 in 16-byte chunks, each read
  back and compared, and starts at 0x0400. The DMP RAM is volatile, so the host loads the image again after every
  power-up. At 400 kHz the load takes about 0.1 s without verify and 0.2 s with verify (computed, see Q1).
- **The stock image** computes a 3-axis (gyro) or 6-axis (gyro and accel) quaternion in Q30, integrated at 200 Hz.
  It also runs gyro auto-calibration, tap detection, Android screen orientation and a pedometer. The FIFO output
  rate is at most 200 Hz. The FIFO packet is 0 to 32 bytes, depending on the features. The host enables features by
  writing DMP *instruction bytes* into fixed code addresses (`CFG_*`).
- **License:** the image and the Motion Driver code are proprietary InvenSense software. The license limits them to
  InvenSense parts and lets you distribute them only inside your own application, to your own customers. A crate on
  crates.io under MIT/Apache-2.0/EUPL-1.2 **must not embed the image bytes.** The existing crates `mpu6050-dmp`,
  `drogue-mpu-6050` and `mpu9250-dmp` embed them anyway, under Apache-2.0 or MIT, with no InvenSense notice.
- **The register crate** has no 0x6D–0x71. It also models the DMP bits as reserved padding: `USER_CTRL` bits 7 and 3
  and `INT_ENABLE`/`INT_STATUS` bit 1.
- **Recommendation:** keep the DMP out of `mpu6050-ng` for now. Add the five registers and the three DMP bits to
  `mpu6050-registers`, plus a burst-write primitive in the core. A later, separate `mpu6050-dmp-ng` crate can then
  take the image from the user (`&[u8]`) and never ship it. Host-side Madgwick or Mahony fusion is the better
  default.

## Q1. Loading

### Registers

| Addr | Name (MD 6.12 / i2cdevlib) | Use | Source |
|---|---|---|---|
| 0x6D | `bank_sel` / `BANK_SEL` | DMP memory bank, bits 4–0. i2cdevlib also sets bit 6 (prefetch) and bit 5 (user bank) | [S1] `inv_mpu.c` L485, [S3] `MPU6050.h` L169, L426–L429, `MPU6050.cpp` `setMemoryBank` L3046–L3051 |
| 0x6E | `mem_start_addr` / `MEM_START_ADDR` | byte address in the bank | [S1] L486, [S3] L170 |
| 0x6F | `mem_r_w` / `MEM_R_W` | data port. A burst increments the address in the bank | [S1] L482, [S3] L171 |
| 0x70, 0x71 | `prgm_start_h` / `DMP_CFG_1`, `DMP_CFG_2` | program start address, big endian, written as one 2-byte burst | [S1] L487, `mpu_load_firmware` L2870–L2873, [S3] L172–L173 |
| 0x6A bit 7 | `BIT_DMP_EN` | run the DMP | [S1] L383, [S8] `inv_mpu_iio.h` L305 |
| 0x6A bit 3 | `BIT_DMP_RST` | reset the DMP | [S1] L385, [S8] L302 |
| 0x38 bit 1 | `BIT_DMP_INT_EN` | DMP interrupt | [S1] L388, [S8] L268 |

All five addresses are confirmed by two independent code bases [S1, S3]. The RE project's manual lists the same
addresses [S16 `docs/manual/07-host-interface.md` L21–L24]. The public register map, revision 4.0, **omits 0x6D–0x71
entirely**: its table jumps from `PWR_MGMT_2` (0x6C) to `FIFO_COUNTH` (0x72). It also shows `USER_CTRL` bits 7 and 3
as `-` [S12, register table p. 8 and §4.29]. The current TDK revision 4.2 is also expected to omit them, but I could
not download it to check (unverified).

`mpu_write_mem` writes `BANK_SEL` and `MEM_START_ADDR` as one 2-byte burst from 0x6D, then the data as one burst to
0x6F. It refuses a transfer that would cross a bank boundary [S1 `mpu_write_mem` L2779–L2801]. The doc comment
says: "The DMP memory is only accessible when the chip is awake" [S1 L2772–L2773].

### Sizes and addresses

| Item | Value | Source |
|---|---|---|
| Bank size | 256 bytes (`.bank_size = 256`) | [S1] `inv_mpu.c` L509, [S3] `MPU6050_DMP_MEMORY_BANK_SIZE` L435 |
| Banks | 8 per i2cdevlib (`MPU6050_DMP_MEMORY_BANKS 8`). The RE manual says 3 KB of memory, 0x000–0xBFF, and host reads of 0xC00–0xFFF return 0 (unverified) | [S3] L434; [S16] `docs/manual/02-memory.md` §2.1–2.2 |
| Image size, MD 6.12 | `#define DMP_CODE_SIZE (3062)` | [S1] `inv_mpu_dmp_motion_driver.c` L254 |
| Image size, MotionApps 2.0 | `MPU6050_DMP_CODE_SIZE 1929` | [S3] `MPU6050_6Axis_MotionApps20.cpp` L114 |
| Start address, MD 6.12 | `sStartAddress = 0x0400` | [S1] `inv_mpu_dmp_motion_driver.c` L464 |
| Start address, MotionApps 2.0 | `setDMPConfig1(0x03); setDMPConfig2(0x00)`, so 0x0300 | [S3] `MPU6050_6Axis_MotionApps20.cpp` L341–L343 |
| Write chunk | `#define LOAD_CHUNK (16)`, "Must divide evenly into st.hw->bank_size" | [S1] `inv_mpu.c` `mpu_load_firmware` L2849–L2850 |
| Load address | 0. The loop writes `firmware[ii]` to memory address `ii` | [S1] L2860–L2868 |

### Verify step

`mpu_load_firmware` writes each 16-byte chunk, reads it back with `mpu_read_mem` and `memcmp`s it. It returns `-2`
on a mismatch. Only then does it write the start address to 0x70 [S1 L2860–L2873]. It refuses a second load while
`dmp_loaded` is set [S1 L2853–L2855]. i2cdevlib `writeMemoryBlock` also verifies each chunk by default
(`verify=true`) [S3 `MPU6050.cpp` L3099–L3170]. `mpu6050-dmp` does **not** verify: `write_bank` only writes
[S5 `src/firmware_loader.rs`]. `mpu9250-dmp` has a `TODO` instead of a verify [S7 `src/dmp.rs` L160].

### Volatility

The image is volatile, so the host must load it again after every power cycle.
- MD 6.12 clears `dmp_loaded` in `mpu_init` [S1 L760] and loads again on each init.
- i2cdevlib says: "it seems to be volatile memory, so it has to be done each time (it only takes ~1 second though)"
  [S3 `MPU6050_6Axis_MotionApps612.cpp` L130–L132].
- The RE manual says: there is no ROM or flash. The memory "keeps its contents across a device reset
  (`PWR_MGMT_1` = 0x80) and across DMP_RST, and loses them at power-off" [S16 `docs/manual/02-memory.md` §2.1]. The
  part about surviving a device reset is unverified. Do not rely on it, because MD and i2cdevlib both load after the
  reset.

### Load time at 400 kHz (computed, not measured)

One I²C byte takes 9 SCL clocks, which is 22.5 µs at 400 kHz.

| Scheme | Bytes on the bus per 16-byte chunk | Chunks | Time |
|---|---|---|---|
| Wire floor (data only, no addressing) | 16 | 192 | 3062 × 9 / 400 000 ≈ 69 ms |
| MD 6.12 without verify: `BANK_SEL` burst (addr, reg, 2) plus data (addr, reg, 16) | 4 + 18 = 22 | 192 | ≈ 95 ms |
| MD 6.12 with verify: plus another `BANK_SEL` burst and a read (addr, reg, addr, 16) | 22 + 4 + 19 = 45 | 192 | ≈ 195 ms |

3062 / 16 rounds up to 192 chunks. Start and stop conditions, clock stretching and host overhead add to these
times. The i2cdevlib comment "~1 second" is not tied to a bus speed (unverified). It probably reflects 100 kHz AVR
targets that read the image from PROGMEM byte by byte. On the MPU-6000 over SPI, register writes run at 1 MHz at
most [S13 p. 9 and §7.10], so the load takes at least 3062 × 8 / 1 MHz ≈ 25 ms plus overhead.

## Q2. The stock image (Motion Driver 6.12)

### What it computes

From `main.c` L818–L833 and the features guide [S1, S2]:

| Mask | Feature | Notes |
|---|---|---|
| `DMP_FEATURE_LP_QUAT` 0x004 | 3-axis (gyro only) quaternion, integrated at 200 Hz | excludes `6X_LP_QUAT` |
| `DMP_FEATURE_6X_LP_QUAT` 0x010 | 6-axis (gyro and accel) quaternion, at 200 Hz | no magnetometer. 9-axis fusion is the host-side MPL binary library [S2 §5] |
| `DMP_FEATURE_GYRO_CAL` 0x020 | "Calibrates the gyro data after eight seconds of no motion" | subtracts the bias from the quaternion, and from the gyro output with `SEND_CAL_GYRO` [S1 `dmp_enable_gyro_cal` L1122–L1140] |
| `DMP_FEATURE_TAP` 0x001 | tap on X, Y and Z, up to 4 taps | thresholds through `dmp_set_tap_*` |
| `DMP_FEATURE_ANDROID_ORIENT` 0x002 | portrait and landscape screen rotation, "Google's screen rotation algorithm" | |
| `DMP_FEATURE_PEDOMETER` 0x008 | step count and walk time | "Pedometer is always enabled" [S1 L1094]. Counts after 5 s of steps. Read from DMP memory, not the FIFO (`D_PEDSTD_STEPCTR` = 768 + 0x60) [S1 L236, `dmp_get_pedometer_step_count` L907; S2 §4] |
| `DMP_FEATURE_SEND_RAW_ACCEL` 0x040, `SEND_RAW_GYRO` 0x080, `SEND_CAL_GYRO` 0x100 | sensor data into the FIFO | raw and cal gyro exclude each other |

Feature masks: [S1 `inv_mpu_dmp_motion_driver.h` L40–L48].

### Rates

- `#define DMP_SAMPLE_RATE (200)` [S1 `inv_mpu_dmp_motion_driver.c` L476]. `mpu_set_dmp_state(1)` forces the sensor
  sample rate to this value [S1 `inv_mpu.c` L2899].
- `dmp_set_fifo_rate(rate)` returns -1 if `rate > DMP_SAMPLE_RATE`. It writes the divider `200 / rate - 1` to `D_0_22`
  (DMP memory 534) [S1 L681–L700]. **The maximum output rate is 200 Hz.** Lower rates are integer divisions of 200.
- The product specification gives the motivation: motion algorithms "should be run at a high rate, often around
  200Hz" [S13 §7.9].

### FIFO packet

`dmp_enable_feature` computes the length, and `dmp_read_fifo` parses the fields in this order [S1 L1098–L1106,
L1281–L1340]:

| Order | Field | Bytes | Present when |
|---|---|---|---|
| 1 | quaternion w, x, y, z, each a big-endian `i32` | 16 | `LP_QUAT` or `6X_LP_QUAT` |
| 2 | accel x, y, z, big-endian `i16` | 6 | `SEND_RAW_ACCEL` |
| 3 | gyro x, y, z, big-endian `i16` | 6 | `SEND_RAW_GYRO` or `SEND_CAL_GYRO` |
| 4 | gesture (tap and orientation) | 4 | `TAP` or `ANDROID_ORIENT` |

`#define MAX_PACKET_LENGTH (32)` [S1 L474]. i2cdevlib's MotionApps 6.12 uses 16 + 6 + 6 = 28 bytes
[S3 `MotionApps612.cpp` L374–L378]. Its ASCII comment puts gyro before accel [L120–L127]. Its code reads accel from
bytes 16–21 and gyro from bytes 22–27, which matches MD. MotionApps 2.0 uses a different, 42-byte packet
[S3 `MotionApps20.cpp` L118–L125, L371].

### Quaternion format: Q30

The FIFO-corruption check shifts each component right by 16 to Q14. It then requires the squared magnitude to be
within `QUAT_MAG_SQ_NORMALIZED (1L<<28)` ± `1L<<24` [S1 L481–L484, L1303–L1315]. (2¹⁴)² = 2²⁸, so the 32-bit value
is Q30: 1.0 = 2³⁰. Bias conversions use the same `>> 30` scaling [S1 L597–L599]. A failed check resets the FIFO,
because "if an I2C error occurs, the FIFO reads might become misaligned" [S1 L1295–L1299]. A new driver should
copy this check.

Note: `mpu6050-dmp` divides the full `i32` by 16384 and documents "scaled by 2^14" [S5 `src/quaternion.rs`
L33–L59]. The result is 2¹⁶ times too large, so its README calls `.normalize()` afterwards.

### How features are enabled: code patching, not register bits

The `CFG_*` "keys" are addresses **inside the code**, and the host writes **DMP opcodes** to them. Examples:
- `dmp_enable_6x_lp_quat(1)` writes `DINA20, DINA28, DINA30, DINA38` to `CFG_8` (2718). Disabling writes four
  `0xA3` [S1 L1173–L1187]. `DINA20 = 0x20` and so on are opcode names [S1 `dmpKey.h` L318ff].
- `CFG_15` (2727) selects which sensor words go into the FIFO. `CFG_27`, `CFG_20` and `CFG_ANDROID_ORIENT_INT` switch
  gestures. `CFG_MOTION_BIAS` (1208) switches gyro calibration, using 9-byte instruction sequences [S1
  L1008–L1082, L1131–L1140].
- `dmp_set_orientation` writes axis selectors to `FCFG_1`, `FCFG_2`, `FCFG_3` and `FCFG_7` (1062–1088) [S1
  L522–L575].
- `dmp_set_interrupt_mode` swaps an 11-byte sequence at `CFG_FIFO_ON_EVENT` (2690) [S1 L1226–L1243].
- Data parameters are plain memory words: the integration scale `GYRO_SF = 46850825` goes to `D_0_104`, and the
  FIFO divider goes to `D_0_22` [S1 L477, L1002–L1006, L693].

`dmpKey.h` (494 lines) and `dmpmap.h` (264 lines) name these addresses. Neither file documents the semantics.

**What the "captured" images are.** I diffed the stock MD 6.12 `dmp_memory` against the i2cdevlib MotionApps 6.12
`dmpMemory`. They differ in 282 bytes: 257 in the data banks 0–3, and 25 in code. The 25 code bytes are exactly
these patches:
- `CFG_8`: 6-axis quaternion on.
- `CFG_15`: raw accel and gyro on.
- `CFG_27`: gestures off.
- `CFG_6`: the `dmp_set_fifo_rate` trailer.
- `FCFG_1` (2 bytes): orientation.

The divider in `D_0_22` is 0x0001 instead of 0x0005. The stock image already has gyro calibration on, and
`CFG_GYRO_RAW_DATA` holds the *calibrated* gyro pattern (`B2 8B B6 9B`). So the "raw gyro" in i2cdevlib packets is
the calibrated gyro (my inference from the bytes). The i2cdevlib comment agrees: "a capture of the DMP Firmware
V6.1.2 after all the messy changes were made" [S3 `MotionApps612.cpp` L134]. `mpu6050-dmp` and `drogue-mpu-6050` ship the same capture
byte for byte (SHA-256 prefix `ae42d0be801847e5`). `mpu9250-dmp` ships the stock image byte for byte (prefix
`0058cbb783c93063`). Method: I extracted the arrays and diffed them with a short Python script.

## Q3. License

### Motion Driver source and image

- Every MD 6.12 file starts with: `Copyright (C) 2011-2012 InvenSense Corporation, All Rights Reserved. See included
  License.txt for License information.` [S1 `inv_mpu.c` L1–L6, `inv_mpu_dmp_motion_driver.c` L1–L6]. `dmpKey.h` and
  `dmpmap.h` say `Copyright (C) 2011 InvenSense Corporation, All Rights Reserved.` [S1].
- The GitHub mirror has **no `License.txt`**, so I could not read the exact MD 6.12 license (unverified). Its PDF app
  notes are marked "CONFIDENTIAL & PROPRIETARY" [S2]. The package is a download from the TDK developer portal behind
  a registration and a click-through license [S11].
- The current TDK click-through **Software License Agreement** [S10] covers all Developer's Corner downloads and lists
  MPU-6000 and MPU-6050 in Exhibit A. Relevant text:
  - §3.1: "non-exclusive, non-transferable, non- sublicensable rights to: (a) incorporate the Software into Licensee
    Applications solely for use with the TDK InvenSense Products … (e) distribute the Software solely as incorporated
    in Licensee Applications solely and exclusively for use with InvenSense Products included therein to actual
    customers of Licensee."
  - §2.6: Licensee Applications "incorporate the Software (in Binary Code only)".
  - §2.2: "Confidential Information" includes "(i) the Software".
  - §4.2: "Licensee will have no right to, and will not, (a) transfer, sublicense, distribute, modify, translate,
    create derivative works of or reproduce Software … except as expressly permitted in Section 3; (b) decompile,
    reverse engineer or disassemble the Binary Code; or (c) take any actions, including combining or distributing the
    Software with open source software, that would cause the Software … to become subject to … any other open source
    license that imposes any limitation, restriction or condition requiring that the Software … (i) be disclosed or
    distributed in source code form; (ii) be licensed on terms inconsistent with the terms of this Agreement."
- For contrast, the older InvenSense `License.txt` in AOSP (for the `libsensors_iio` binaries, **not** the Motion
  Driver) allows a licensee "to reproduce and distribute the Software complete, unmodified and only for use with a
  InvenSense Product". Section 2.3 requires that "a copy of this Agreement accompanies such distribution" [S14].

### Can a crates.io crate under MIT/Apache-2.0/EUPL-1.2 embed the image?

**No.** This is an engineering reading, not legal advice.
- A crate on crates.io is a public source distribution to everyone. The license allows distribution only "as
  incorporated in Licensee Applications" to "actual customers", in binary form.
- MIT, Apache-2.0 and EUPL-1.2 all grant sublicensable rights to copy and modify. That contradicts §3.1
  ("non-sublicensable") and §4.2(a) and (c).
- The image cannot pick up the crate's license. Putting it under `LICENSES/` as `LicenseRef-InvenSense` would not
  help either, because the license does not allow redistribution of this kind.
- REUSE compliance would also fail: there is no license text we may ship.

The "captured" images (Q2) are modified copies of InvenSense's image. They are derivative works, not clean-room
work.

### How existing projects handle it

| Project | Ships image? | Declared license | InvenSense notice? |
|---|---|---|---|
| i2cdevlib MotionApps20/612 | yes, 1929 / 3062 B | MIT header (Jeff Rowberg) [S3 L12–L30] | provenance comment only: "Source is from the InvenSense MotionApps v2 demo code" [S3 `MotionApps20.cpp` L87–L94] |
| `mpu6050-dmp` 0.6.1 | yes, 3062 B capture | Apache-2.0 [S5 `Cargo.toml` L9] | none |
| `drogue-mpu-6050` 0.1.0 | yes, same capture | Apache-2.0 [S6] | none |
| `mpu9250-dmp` 1.0.0 | yes, stock 3062 B | MIT [S7] | none |
| SparkFun MPU-9250 DMP (Arduino) | yes, MD 6.1 source | repo `LICENSE.md` says MIT. The vendored `inv_mpu*.c` keep the InvenSense header [S15] | header kept |
| navX-MXP firmware | **no** | MIT for its own code | makes users register, accept the InvenSense license and download MD 6.1.2 themselves, because the license prevents redistribution [S18] |
| InvenSense's own Linux driver (Android trees) | **no**, user space writes it | GPL | sysfs `dmp_firmware`: "DMP firmware code is loaded into this entry" [S9 README L434–L437] |

Most hobby projects ignore the issue. navX and InvenSense's own kernel driver keep the image out of the open-source
artifact.

## Q4. Existing drivers that upload the DMP

| Driver | Language / license | Image | API shape |
|---|---|---|---|
| `mpu6050-dmp` 0.6.1 (barafael, fork of drogue) [S5] | Rust, `embedded-hal` 1 plus optional `embedded-hal-async`, Apache-2.0 | i2cdevlib 6.12 capture, `pub const FIRMWARE: [u8; 3062]` | `Mpu6050::new(i2c, Address)`, `initialize_dmp(&mut delay)` (reset, config, load, start 0x0400, FIFO on, DMP on), `get_fifo_count()`, `read_fifo(&mut buf)`, `Quaternion::from_bytes(&buf[..16])`, `YawPitchRoll`, `Gravity`. Fixed 28-byte packet, no feature selection, no verify, I²C only |
| `drogue-mpu-6050` 0.1.0 [S6] | Rust, Apache-2.0, last release 2020 | same capture | predecessor of the above |
| `mpu9250-dmp` 1.0.0 [S7] | Rust, `linux-embedded-hal`, MIT, last release 2018 | stock MD 6.12, `DMP_CODE_SIZE: u16 = 3062`, start 0x0400 | `DigitalMotionProcessor::new`, `initialize(sample_rate)`, `write_memory` / `read_memory(mem_addr)`, `enable_6x_lp_quat`, `read_fifo() -> DmpSample`. Linux only, no verify |
| i2cdevlib MotionApps 2.0 / 6.12 / 4.1 (9-axis) [S3] | C++ Arduino, MIT header | 1929 B (v2, start 0x0300, 42-byte packet), 3062 B (v6.12 capture, start 0x0400, 28-byte packet) | `dmpInitialize()`, `setDMPEnabled()`, `dmpGetCurrentFIFOPacket()`, `dmpGetQuaternion/Accel/Gyro/Gravity/YawPitchRoll()`. Generic `writeMemoryBlock(data, size, bank, addr, verify)` |
| InvenSense Motion Driver 6.12 [S1] | C, proprietary | stock 3062 B | `dmp_load_motion_driver_firmware`, `dmp_set_orientation`, `dmp_enable_feature(mask)`, `dmp_set_fifo_rate`, `mpu_set_dmp_state`, `dmp_read_fifo`, tap and orientation callbacks |
| Linux mainline `inv_mpu6050` [S8] | C, GPL-2.0 | **none** | defines `DMP_EN`, `DMP_RST` and `DMP_INT_EN` only to keep them off. No firmware loading (grep of the driver directory finds no `BANK_SEL` or `MEM_R_W`) |
| InvenSense `inv_mpu` (old Android kernel trees) [S9] | C, GPL | user-supplied (`dmpDefaultMPU6050.c` in the vendor tree) | sysfs `dmp_firmware`, `firmware_loaded`, `dmp_on`, `dmp_output_rate`, `quaternion_on` |

Other Rust MPU-6050 crates on crates.io (`mpu6050`, `mpu6050-async`, `edrv-mpu6050`, `mpu6050-driver` and others) do
not load the DMP, judging by their crates.io descriptions. I did not read their sources (unverified).

## Q5. Custom firmware

### What is documented

Nothing official. InvenSense calls the DMP "a fast, low power, programmable, embedded lightweight processor"
[S2 §4]. It publishes no ISA, memory map or toolchain. The product specification says only that the DMP output "can
be read from the DMP's registers, or can be buffered in a FIFO" [S13 §7.9]. `dmpKey.h` and `dmpmap.h` give
addresses and opcode *names* (`DINA20` and so on) without semantics. I found no InvenSense statement for or against
custom DMP code, other than the license ban on reverse engineering [S10 §4.2(b)].

### Reverse-engineering efforts

- **Noah Zerkin / i2cdevlib (about 2012).** i2cdevlib thanks Noah Zerkin "for all of the DMP reverse-engineering he
  did". It says the original source is "unavailable, unless you happen to be amazing as decompiling binary by hand"
  [S3 `MotionApps20.cpp` L87–L94]. That work recovered the *init and configuration sequence*, not the ISA.
- **Patching by keys.** Every driver that enables a feature patches DMP code, as Q2 shows. That is the only
  "custom behavior" with real field use. It only toggles between alternatives that InvenSense shipped.
- **jabezwinston/Reverse-Engineering-InvensenseDMP (2026)** [S16]. Its README claims:
  - "the ISA is decoded on silicon — 99.92 % of MPU-6050-family code bytes".
  - An assembler (`tools/dmpasm.py`), a decoder, annotated listings of 13 firmware images, and a programmer's manual
    (`docs/manual/`).
  - "It needs no vendor firmware at all … Custom programs … run on real MPU-6050 silicon exactly as predicted".
  - Cycle costs on an MPU-6050 at 8.199 MHz: "5 per pointer/mode byte, 18 per MOV, 28 per add, 58 per multiply and
    60 per MAC".
  - Memory map: 0x000–0x00D sample page, data up to 0x3FF, code 0x400–0xBFF, default entry 0x400.

  The sibling repo **opendmp** [S17] claims a Python-subset compiler and a cycle-accurate emulator. Its 13 examples
  run "bit-exact on both parts". Its example program is a complementary filter.

  Caveats:
  - Single author.
  - Both repos are from 2026: created 2026-09-23 and 2026-11-07, with 0 and 1 stars.
  - **No license file.** All rights are reserved by default, so we cannot reuse its code.
  - Its own README warns that "several confident-looking results … turned out to be measurement artifacts".
  - Its `corpus/` holds vendor images under InvenSense headers.

  I read the documentation, not the experiments. All capability claims above are **unverified** by me.

### Realistic assessment

- **Effort.** Before using the RE work you would have to reproduce it on our own bench: the probes, the
  assembler, and validation against the stock packet. Then you would write and verify a fusion program in an
  undocumented, wrapping Q30 fixed-point ISA with ±32-byte branches and about 2 KB of code space. That is weeks to
  months of work for a small gain.
- **Risk.**
  - *Legal:* the RE ban in §4.2(b) binds anyone who accepted the TDK license. Interoperability exceptions such as EU
    Directive 2009/24/EC Art. 6 may apply, but I did not assess this.
  - *Technical:* the ISA has no specification, and silicon revisions and clones may differ (unverified). Bugs fail
    silently as wrong numbers, not as errors.
  - *Hardware:* low, because the RAM is volatile. "There is no flash to brick — a power cycle restores" [S16
    `bench/README.md` L40].
  - *Supply:* the MPU-6050 is not recommended for new designs per TDK's lifecycle status (unverified), and many
    modules use clone dies (unverified). Whether clones even contain a working DMP is not established (unverified).
- **Payoff.** The DMP saves the host about one fusion update per sample, plus I²C traffic (Q5 alternatives). On a
  Cortex-M4F that cost is small.

### Alternative: host-side fusion

- **Madgwick (2010):** the IMU (6-axis) update "requires 109 scalar arithmetic operations": 18 additions, 20
  subtractions, 57 multiplications, 11 divisions and 3 square roots. The MARG version needs 277 [S19].
- **Mahony:** a complementary filter with a PI correction on the gyro. Its cost is in the same order as Madgwick's.
  I found no primary operation count (unverified).
- **Cost estimate (unverified, not measured).**
  - **Cortex-M4F:** single-precision add and multiply are mostly single-cycle FPU instructions. Divide and square root
    take more than 10 cycles each. One 6-axis update should take around 1 000 cycles, which is about 6 µs at 168 MHz
    and about 1 % CPU at 200 Hz.
  - **Cortex-M0+:** there is no FPU, so each float operation is a soft-float library call of tens to hundreds of
    cycles. A 6-axis update should take around 10 000–20 000 cycles, which is about 80–160 µs at 125 MHz (RP2040) and
    2–4 % CPU at 200 Hz.
  - Measure on target with `DWT_CYCCNT` (M4) or a timer (M0+) before quoting numbers.
- **Rust crates:** `ahrs` 0.8.0 (Madgwick and Mahony, MIT), `madgwick` 0.1.1 (japaric, MIT OR Apache-2.0), `dcmimu`
  0.3.0 (no_std DCM, MIT), and `imu-fusion` 0.2.6 (port of x-io Fusion), all from crates.io metadata. I did not check
  their no_std support in source.
- **What the DMP adds over host fusion:** 200 Hz integration while the host polls slowly, gyro auto-calibration, and
  the pedometer and tap features. A host running at 200 Hz from the FIFO gets the same integration rate.

## Q6. Recommendation for this driver

### Current state of the repo

- `mpu6050-registers` maps register map revision 4.0 plus the offset registers. It has **no 0x6D, 0x6E, 0x6F, 0x70 or
  0x71**. The full list of addresses jumps from 0x6C to 0x72. The crate states "The map has no banks"
  (`mpu6050-registers/src/lib.rs` L8).
- `UserCtrl` (0x6A) models bit 3 (`DMP_RESET`) and bit 7 (`DMP_EN`) as reserved `__` padding
  (`mpu6050-registers/src/power.rs` L37–L38, L46–L47).
- `IntEnable` and `IntStatus` model bit 1 (`DMP_INT_EN` / `DMP_INT`) as part of a 2-bit padding
  (`mpu6050-registers/src/interrupt.rs` L39, L62).
- The `Interface` trait in `mpu6050-ng` is sealed and has only `read_registers` (burst) and `write_register`
  (**single byte**) (`mpu6050-ng/src/driver.rs` L51–L63). DMP loading needs a burst write to `MEM_R_W`, so an
  external crate cannot load the DMP through the public API today. `fifo_read` returns `RawSample` frames, not raw
  bytes (`driver.rs` L626), so DMP packets cannot be read either.

### Options

| Option | Pros | Cons |
|---|---|---|
| **A. Skip the DMP** | No license exposure, no undocumented behavior to support | Users who want on-chip quaternions go to `mpu6050-dmp` |
| **B. DMP primitives in the core** (registers 0x6D–0x71, `DMP_EN` / `DMP_RST` / `DMP_INT` bits, `write_registers` burst, `read_memory` / `write_memory(addr, &[u8])` that respect banks, raw FIFO byte read) | Small, fully documented by two code bases. Contains no InvenSense code. Lets anyone build a DMP layer on top. Also serves the RE / custom-firmware route | Adds API for registers the public register map omits, so it needs care in docs and the simulator (`mpu6050-sim`) |
| **C. Separate `mpu6050-dmp-ng` crate, user supplies the image** (`load(&[u8], start: u16)`, verify per chunk, MD-6.12 key table, packet parser with the Q30 norm check) | Clean license: we ship code that *talks to* the DMP, not the DMP. Same model as InvenSense's own Linux driver and navX | Users must get the image (TDK portal or i2cdevlib) and accept its license. Key addresses (`CFG_*`, `D_0_22`) and opcode patches are facts taken from proprietary source. Their copyrightability is unclear (unverified) and needs a careful clean description |
| **D. Separate crate that embeds the image** | Easiest for users, like `mpu6050-dmp` | **Not allowed** by the TDK license (Q3). Incompatible with MIT/Apache/EUPL and REUSE. Risks a takedown of the crate |

**Recommendation:** do **B now** at small scope, defer **C**, and reject **D**.
- **B:** add the five registers and three bits to `mpu6050-registers`. In the core, add a burst `write_registers` to
  the sealed `Interface`, plus `read_memory` and `write_memory` that respect banks.
- **Defer C:** build it only if users ask for it. Make it take `&[u8]`, verify every chunk, implement MD's quaternion
  norm check, and support only the 6-axis quaternion and raw sensor features. Document that the image is
  "InvenSense Motion Driver 6.12, 3062 bytes, start 0x0400, obtain from TDK".
- **Recommend host fusion in the docs:** FIFO at 200 Hz plus Madgwick or Mahony is the default path. It also works on
  clones.
- **Watch the RE work.** If it gets a license and independent reproduction, an open DMP program could later fill the
  slot in option C without any InvenSense bytes.

## Sources

Repos were read at the commits shown. Line numbers refer to those commits.

- [S1] InvenSense Motion Driver 6.12, unofficial GitHub mirror, commit `f3462c443f51ceabcf83feec61aed8f5fd40a439`:
  - https://github.com/JokinYang/motion_driver_6.12/blob/f3462c443f51ceabcf83feec61aed8f5fd40a439/arm/STM32F4_MD6/Projects/eMD6/core/driver/eMPL/inv_mpu.c
  - https://github.com/JokinYang/motion_driver_6.12/blob/f3462c443f51ceabcf83feec61aed8f5fd40a439/arm/STM32F4_MD6/Projects/eMD6/core/driver/eMPL/inv_mpu_dmp_motion_driver.c
  - `inv_mpu_dmp_motion_driver.h`, `dmpKey.h` and `dmpmap.h` in the same directory.
  - `…/User/src/main.c` L805–L859.
  - The msp430 copy of `dmp_memory` is byte-identical to the ARM one.
- [S2] Motion Driver 6.12 app notes in the same mirror, `documentation/`: "App Note 2 – Features Guide" (AN-EMAPPS-0.0.6
  rev 1.1, 05/05/2015) §4–5, and "App Note 3 – Porting Guide" rev 1.2 §12.
- [S3] jrowberg/i2cdevlib, commit `a98805775f5c14b618387742d5ac6ac9c14e215e`, `Arduino/MPU6050/`: `MPU6050.h`,
  `MPU6050.cpp`, `MPU6050_6Axis_MotionApps20.cpp`, `MPU6050_6Axis_MotionApps612.cpp`.
  https://github.com/jrowberg/i2cdevlib/tree/a98805775f5c14b618387742d5ac6ac9c14e215e/Arduino/MPU6050
- [S5] barafael/mpu6050-dmp-rs, commit `e98ff37dae475745bed83773047d073ad0ef7fc6`: `src/dmp_firmware.rs`,
  `src/firmware_loader.rs`, `src/sensor.rs` L60–L80, `src/quaternion.rs`, `README.md`, `Cargo.toml`.
  https://github.com/barafael/mpu6050-dmp-rs. Crate `mpu6050-dmp` 0.6.1, license Apache-2.0 (crates.io API).
- [S6] drogue-iot/drogue-mpu-6050, commit `a4f35f8afdd323789bb568b45b1f9096eeaf363a`, `src/dmp_firmware.rs`.
  https://github.com/drogue-iot/drogue-mpu-6050. Crate 0.1.0, Apache-2.0.
- [S7] braincore/mpu9250-dmp-rs, commit `fe22f2a5785551a46f31fffabb7e785035a4f738`: `src/dmp.rs`,
  `src/dmp_constants.rs`. https://github.com/braincore/mpu9250-dmp-rs. Crate 1.0.0, MIT.
- [S8] Linux mainline `drivers/iio/imu/inv_mpu6050/inv_mpu_iio.h` L268–L305, torvalds/linux commit
  `28a23309c8e40d651faf4cc3cc9b71458a11b987`.
  https://github.com/torvalds/linux/blob/28a23309c8e40d651faf4cc3cc9b71458a11b987/drivers/iio/imu/inv_mpu6050/inv_mpu_iio.h
- [S9] InvenSense `inv_mpu` README, Android Tegra kernel 3.10 (lollipop), L75, L408–L437.
  https://android.googlesource.com/kernel/tegra/+/android-tegra-flounder-3.10-lollipop-release/drivers/iio/imu/inv_mpu/README
- [S10] TDK InvenSense Software License Agreement, §2, §3.1, §4.2, Exhibit A, read 2026-12-05.
  https://invensense.tdk.com/en-us/software-license-agreement
- [S11] TDK developer software downloads (registration required).
  https://invensense.tdk.com/developers/software-downloads/
- [S12] MPU-6000/MPU-6050 Register Map and Descriptions, RM-MPU-6000A-00 rev 4.0 (SparkFun mirror).
  https://cdn.sparkfun.com/datasheets/Sensors/Accelerometers/RM-MPU-6000A.pdf
- [S13] MPU-6000/MPU-6050 Product Specification, PS-MPU-6000A-00 rev 3.1, 10/24/2011, §5.3–5.4 and §7.9 (SparkFun
  mirror). https://cdn.sparkfun.com/datasheets/Components/General%20IC/PS-MPU-6000A.pdf
- [S14] InvenSense `License.txt` for libsensors_iio, AOSP.
  https://android.googlesource.com/platform/hardware/invensense/+/master/6515/libsensors_iio/License.txt
- [S15] sparkfun/SparkFun_MPU-9250-DMP_Arduino_Library: `LICENSE.md` and `src/util/inv_mpu_dmp_motion_driver.c`
  header. https://github.com/sparkfun/SparkFun_MPU-9250-DMP_Arduino_Library
- [S16] jabezwinston/Reverse-Engineering-InvensenseDMP, commit `b735e5018bf97725d779afd1651546cb370cefa0`:
  `README.md`, `UNKNOWNS.md`, `docs/manual/02-memory.md`, `docs/manual/07-host-interface.md`.
  https://github.com/jabezwinston/Reverse-Engineering-InvensenseDMP
- [S17] jabezwinston/opendmp, `README.md`. https://github.com/jabezwinston/opendmp
- [S18] kauailabs/navxmxp, `INVENSENSE_LICENSE_README.txt`.
  https://github.com/kauailabs/navxmxp/blob/master/INVENSENSE_LICENSE_README.txt
- [S19] S. Madgwick, "An efficient orientation filter for inertial and inertial/magnetic sensor arrays", internal
  report, 2010, operation counts in §3 and the appendices.
  https://courses.cs.washington.edu/courses/cse466/14au/labs/l4/madgwick_internal_report.pdf
- crates.io API, read 2026-12-05, for crate versions, licenses and descriptions: `https://crates.io/api/v1/crates/<name>`.
