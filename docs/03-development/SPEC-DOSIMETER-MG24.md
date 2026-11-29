# SPEC — dosimeter-mg24: noise dosimeter with uncertainty

**Identifier:** `E1-APP.DOSIMETER` · **Date:** 2026-11-17 · **Status:** specified, not yet implemented
**Project:** CK0475 — Probabilistic Machine Learning (UFC 2026.2)
**Hardware:** XIAO MG24 Sense (EFR32MG24B220F1536IM48-B) — analog microphone on the board, BLE 5.3, MVP

---

## 1. Objective

An autonomous device that measures noise exposure and reports over BLE to a phone
**the level with a credibility interval**, not a bare number.

```
what it measures   equivalent sound pressure level over short windows (Leq) and the accumulated dose
what it adds       the uncertainty of each reading, measured by calibration (coverage and sharpness)
what runs          on the MCU: feature extraction + GMM density + level regression
what it shows      phone, over Web Bluetooth (no app to install): level, interval, history, dose
```

---

## 2. Applicability (enters the presentation, slides 2 and 10)

### 2.1 Personal noise dosimeter

In Brazil, **NR-15** sets 85 dB(A) for 8 h with a 5 dB exchange rate: each +5 dB halves
the admissible time. Commercial dosimeters give a number **with no uncertainty**.
Two different cases demand two different decisions:

```
84 dB +-1,5 dB   -> below the limit with confidence
88 dB +-6 dB     -> may be above or below: needs a longer measurement before deciding
```

**Only a probabilistic system distinguishes these two cases.** And a dosimeter is, by
nature, a device with **one** microphone: two would need room in the vest and an
alignment that nobody maintains.

### 2.2 Machine anomalies, one sensor per machine

The density of the normal acoustic landscape is learned with a GMM over bands. Anything that
falls outside it (bearing, belt, cavitation) is flagged. **A machine with two microphones does
not get instrumented; with one, it does.**

### 2.3 Urban noise node network

Each node is cheap, autonomous, and reports **level + uncertainty** when a phone goes past.
Aggregation needs no synchronism between nodes — which is exactly what two microphones on the
same bus require and a network of nodes does not have.

### 2.4 Why this hardware, and not the I2S pair

```
no external wiring        the microphone is on the board: no module, no soldering, no bus
BLE verified              advertising, connections and GATT notify confirmed with a phone
ML accelerator            MVP (Matrix Vector Processor) on the EFR32MG24
public precedent          snore detection on the same hardware using the on-board microphone
```

**Assembly risk: zero.** The previous project failed on a faulty I2S module that
tied the shared bus to ground — that failure mode does not exist here.

---

## 3. Current state verified in this repository (2026-11-17)

```
EXISTS AND WORKS (verified on hardware or by a compiled example)
  crates/efr32mg2x-hal/src/microphone.rs     Microphone::sample() -> Option<u16>
                                             Microphone::level(window) -> Level
                                             power-up on PC8, signal on PC9, IADC 12 bits
  crates/xiao-mg24-bsp/examples/module_mic_level.rs
                                             LED follows the level; one hand clap raises RMS and peak
  BLE 5.3                                    advertising, scanning, connections,
                                             GATT read/write/notify — confirmed from a phone
  BSP Module                                 Module::microphone(), Module::led(), etc.
  PAC                                        MVP_NS and MVP_S registers present

DOES NOT EXIST
  continuous capture at a fixed rate         the driver does SINGLE conversions, one at a time
  per-band features                          no band extraction and no log-mel
  model inference                            no GMM, no regression, no calibration
  dosimeter GATT service                     no level/interval/dose service
  MVP driver                                 the registers exist in the PAC, the HAL driver does not
  dosimeter-mg24 application                 does not exist
```

**Consequence:** the only uncertainty that can change the plan is the **sustained sample
rate** of the IADC in this driver. It is measured in task `E1-MIC.1` before anything else.

---

## 4. Architecture

```
analog microphone (PC9)
   |
   v
IADC 12 bits  --(rate to be measured: target >= 4 kHz)-->  sample ring
   |
   v
DC offset removal  ->  windows of 256 samples (16 ms at 16 kHz, 64 ms at 4 kHz)
   |
   v
energy bands (8 to 16 bands, Goertzel or 256-point FFT)  ->  feature vector
   |
   +--> density GMM  ->  log-likelihood (acoustic state, anomaly)
   |
   +--> level regression ->  predicted level + variance
   |
   v
Leq per long window (1 s) + accumulated dose (NR-15)
   |
   v
BLE GATT notify  ->  phone (Web Bluetooth) shows level, interval, dose, history
```

**MVP:** accelerates the GMM multiplications (responsibility `E1-MVP.1`). **The application has
to run without it**, with the CPU path as reference — the MVP is an optimisation, not a
correctness requirement.

---

## 5. Work to implement, per task

Each task has an identifier, an input, an output and a **measured acceptance criterion**. The
order is the dependency order: the first ones depend on nothing and unlock the rest.

### E1-MIC.1 — Measure the sustained IADC rate

```
input       current driver (Microphone::sample)
output      a measured number: samples per second in continuous conversion
method      count samples for 10 s with SysTick; print over USART; repeat 3x
acceptance  measured rate with deviation < 5 % across the 3 measurements, recorded in the report
            decides: >= 8 kHz -> full spectral features
                     2-8 kHz  -> wide bands and envelope (plan B, see section 8)
```

### E1-MIC.2 — Continuous capture with a ring buffer

```
input       IADC0 + LDMA (crates/efr32mg2x-hal/src/dma)
output      stream_dma(buf, n) fills a circular ring with no CPU involvement
acceptance  10 s of capture with ZERO dropped samples (overrun counter = 0)
            and a stable RMS reading across 3 consecutive runs
```

### E1-MIC.3 — Offset removal and scaling

```
input       12-bit samples (0..4095, 1,2 V reference)
output      sample centred on zero (i16) and a scale in relative dBFS
acceptance  in absolute silence (room without a fan) the mean value stays < 2 LSB;
            a hand clap at 30 cm produces a peak > 20x the resting RMS
```

### E1-FEAT.1 — Energy bands

```
input       window of 256 samples
output      8 bands (plan B) or 16-24 mel-like bands, on a log scale
acceptance  control: pure tone at 1 kHz -> the matching band dominates by >= 15 dB
            control: white noise -> energy spread out, no band dominates by more than 6 dB
```

### E1-MODEL.1 — GMM density

```
input       features from N windows (real data recorded by the device)
output      coefficients (weights, means, diagonal covariances) in model.rs, const
acceptance  log-likelihood per window on UNSEEN data >= that of a single-covariance
            model (the GMM has to beat the baseline, otherwise it is not used)
            control: windows from the same state (fan) have higher likelihood
            than windows from another state (hand claps) in >= 90 % of cases
```

### E1-MODEL.2 — Level regression with uncertainty

```
input       level of the previous K windows
output      predicted level + variance (Bayesian regression or an approximate GP)
acceptance  90 % interval coverage: between 85 % and 95 % on test data
            sharpness: mean interval width < 6 dB
            control horizon 0 -> error < 1 dB; horizon 20 windows -> larger error AND
            a wider interval (if it does not widen, the model lies about its confidence)
```

### E1-DOSE.1 — NR-15 dosimetry

```
input       Leq per second
output      accumulated dose (%), admissible time remaining
acceptance  numeric control: 85 dB(A) for 8 h -> 100 % dose;
            90 dB(A) for 4 h -> 100 % dose (5 dB exchange rate);
            unit test in the library, without hardware
```

### E1-BLE.1 — Dosimeter GATT service

```
input       XiaoBle (GATT server already functional)
output      a service with 4 characteristics:
              level_leq     f32 in dB(A)            notify 1 Hz
              interval      (min, max) in dB        notify 1 Hz
              dose          f32 in %                notify 0,1 Hz
              command       write: dose reset, notification period
acceptance  phone (nRF Connect) reads the 3 notifications at 1 Hz for 60 s without drops;
            the reset write returns the dose to 0 and the next notification confirms it
```

### E1-BLE.2 — Phone link (Web Bluetooth)

```
input       single HTML page served locally (or a file opened in the browser)
output      level, interval and dose in real time, plus a chart of the last 5 min
acceptance  open it on the phone, pair, watch the values update; hand claps raise the
            level in under 1 s
```

### E1-MVP.1 — GMM acceleration on the MVP (optional)

```
input       MVP_NS/MVP_S registers from the PAC (no HAL driver)
output      accelerated matrix-vector multiplication for the GMM inference
acceptance  (a) result identical to the CPU path (|delta log-ver| < 1e-3);
            (b) inference time measured and compared; if there is no gain >= 2x,
            the task closes as "does not pay off" and the CPU stays the official path
NOTE        the MVP is an optimisation. No other task may depend on it.
```

### E1-APP.1 — dosimeter-mg24 application

```
input       all tasks above
output      /projects/dosimeter-mg24 (its own project) + the app that runs on the board
acceptance  power the board, open the page on the phone, clap 3 times and see the level and the
            interval react; turn the phone off and the dose keeps accumulating on the
            device (local autonomy)
```

### E1-HOST.1 — Training and coefficient generation

```
input       real recordings from the device (USART or BLE), 10-20 clips of 10 s
output      python/treina_gmm.py -> model.rs with const arrays; python/calibra_gp.py
acceptance  the generated file compiles in the workspace; inference in Rust reproduces the
            likelihood computed in Python with |delta| < 1e-3 (round-trip test)
```

---

## 6. Execution order and dependencies

```
1  E1-MIC.1   measure the rate        (blocks the feature decision)      30 min
2  E1-MIC.2   continuous capture      (depends on 1)                       2-3 h
3  E1-MIC.3   offset and scale        (depends on 2)                       1 h
4  E1-FEAT.1  bands                   (depends on 3)                       2 h
5  E1-HOST.1  training + model.rs     (depends on 4 and on recordings)     3 h
6  E1-MODEL.1 GMM on the device       (depends on 5)                       2 h
7  E1-MODEL.2 level + uncertainty     (depends on 5)                       3 h
8  E1-DOSE.1  dosimetry               (independent, unit test)            1 h
9  E1-BLE.1   dosimeter GATT          (independent)                        2 h
10 E1-BLE.2   phone page              (depends on 9)                       2 h
11 E1-APP.1   application             (depends on 6,7,8,9)                 2 h
12 E1-MVP.1   MVP                     (optional, at the end)               4 h
```

---

## 7. Risks and plan B

```
R1 IADC rate < 2 kHz
   plan B: envelope features (RMS and maximum per 64 ms window) and very wide bands
   (2 to 4), keeping P1 and P2 intact — the density becomes one over the envelope, not the spectrum.
   The project stays valid; what changes is the frequency resolution, not the method.

R2 LDMA with IADC not closing (scan needs a trigger)
   plan B: capture by IADC interrupt with a double buffer; the maximum rate is lost but
   continuity is guaranteed. Measure before deciding (task E1-MIC.2).

R3 model does not fit or does not run at 1 Hz
   plan B: diagonal GMM with 8 components x 8 bands = 64 means + 64 variances;
   inference O(K*D) = 512 multiplications per window — trivial for 78 MHz.

R4 coverage calibration fails (badly calibrated intervals)
   plan B is methodological: report the failure and recalibrate by a variance scale
   (temperature), which is a standard and measurable correction.
```

---

## 8. Global acceptance criteria (what the report has to show)

```
1  measured sample rate, with the deviation across runs
2  features validated by two controls (pure tone and white noise)
3  GMM beats the single-covariance baseline in log-likelihood
4  90 % interval coverage between 85 and 95 %, with sharpness < 6 dB
5  dose checked against a hand calculation (85 dB/8 h and 90 dB/4 h)
6  BLE: 60 s of notifications at 1 Hz without drops
7  phone demo reacting to hand claps in < 1 s
8  (optional) MVP equal to the CPU and measured gain, or closed as "does not pay off"
```

---

## 9. Presentation — where the applicability topics enter

```
slide 1   problem: noise exposure is a decision under uncertainty (NR-15)
slide 2   APPLICABILITY 1: personal dosimeter — 84+-1,5 dB vs 88+-6 dB are different decisions
slide 3   APPLICABILITY 2: machine anomalies with one sensor per machine
slide 4   APPLICABILITY 3: network of urban nodes with no synchronism
slide 5   hardware: microphone on the board, no wiring; BLE verified
slide 6   features and density (P1), with the two controls
slide 7   level with uncertainty (P2), coverage and sharpness
slide 8   dose and demonstration on the phone
slide 9   Bayesian optimisation of the hyperparameters (P3)
slide 10  limitations and future work: MVP, more data, absolute calibration in dB SPL
```

**Planned closing sentence:** *a number without uncertainty does not distinguish «está abaixo do limite»
from «não sei se está»; and it is that difference that makes a dosimeter useful.*

---

## 10. What this document does NOT decide

```
- the absolute value in dB SPL: requires an acoustic calibrator. Relative dBFS is reported and
  the limitation is declared. Conversion to dB(A) is done with a weighting curve
  applied in software, documented as an approximation.
- the final sample rate: depends on measurement E1-MIC.1
- whether the MVP pays off: depends on E1-MVP.1
```
