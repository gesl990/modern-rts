#!/usr/bin/env python3
"""
Original procedural DSP sound & music synthesizer (no samples used).

Every .wav file is mathematically synthesized with numpy (oscillators, FM,
ring modulation, filtered noise, envelopes, delay feedback) and exported as
16-bit PCM WAV compatible with Bevy's `wav` feature.
"""
from __future__ import annotations

import wave
from pathlib import Path

import numpy as np

SR = 22050
ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "audio"
OUT.mkdir(parents=True, exist_ok=True)
RNG = np.random.default_rng(20261229)


def save(name: str, data: np.ndarray, gain: float = 0.85):
    data = np.asarray(data, dtype=np.float64)
    peak = np.max(np.abs(data)) + 1e-9
    data = data / peak * gain
    # soft fade-in/out to eliminate clicks
    fade = min(int(SR * 0.006), len(data) // 4)
    data[:fade] *= np.linspace(0.0, 1.0, fade)
    data[-fade:] *= np.linspace(1.0, 0.0, fade)
    pcm = np.clip(data * 32767.0, -32768, 32767).astype(np.int16)
    with wave.open(str(OUT / f"{name}.wav"), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())


def lowpass(x: np.ndarray, alpha: float) -> np.ndarray:
    out = np.zeros_like(x)
    acc = 0.0
    for i, v in enumerate(x):
        acc += alpha * (v - acc)
        out[i] = acc
    return out


def fft_lowpass(x: np.ndarray, cutoff_hz: float) -> np.ndarray:
    spec = np.fft.rfft(x)
    freqs = np.fft.rfftfreq(len(x), 1.0 / SR)
    spec *= 1.0 / (1.0 + (freqs / cutoff_hz) ** 4)
    return np.fft.irfft(spec, n=len(x))


def fft_bandpass(x: np.ndarray, lo: float, hi: float) -> np.ndarray:
    spec = np.fft.rfft(x)
    freqs = np.fft.rfftfreq(len(x), 1.0 / SR)
    env = np.clip((freqs - lo * 0.6) / max(lo * 0.4, 1.0), 0, 1) * np.clip((hi * 1.4 - freqs) / max(hi * 0.4, 1.0), 0, 1)
    return np.fft.irfft(spec * env, n=len(x))


def echo(x: np.ndarray, delays: list[tuple[float, float]]) -> np.ndarray:
    out = x.copy()
    for sec, g in delays:
        d = int(sec * SR)
        if d < len(x):
            out[d:] += g * x[:-d]
    return out


def tvec(sec: float):
    n = int(SR * sec)
    return np.arange(n) / SR, n


def make_sfx():
    # UI clicks & confirm
    t, _ = tvec(0.07)
    save("ui_click", np.sin(2 * np.pi * (1400 - 500 * t / 0.07) * t) * np.exp(-t * 60), 0.45)
    t, _ = tvec(0.18)
    s = np.sin(2 * np.pi * 660 * t) * np.exp(-t * 18)
    m = t > 0.07
    s[m] += np.sin(2 * np.pi * 990 * (t[m] - 0.07)) * np.exp(-(t[m] - 0.07) * 20)
    save("ui_confirm", s, 0.45)

    # Cannon tank shot: sub thump + filtered crack
    t, _ = tvec(0.38)
    phase = 2 * np.pi * np.cumsum(150 * np.exp(-t * 14) + 38) / SR
    thump = np.sin(phase) * np.exp(-t * 12)
    noise = fft_lowpass(RNG.normal(0, 1, len(t)), 900) * np.exp(-t * 26) * 3.2
    save("cannon", thump * 1.2 + noise)

    # Heavy artillery: deep boom + echo rumble
    t, _ = tvec(0.95)
    phase = 2 * np.pi * np.cumsum(95 * np.exp(-t * 5) + 28) / SR
    boom = np.sin(phase) * np.exp(-t * 6)
    rumble = fft_lowpass(RNG.normal(0, 1, len(t)), 260) * np.exp(-t * 3.5) * 4
    save("artillery", echo(boom * 1.4 + rumble, [(0.19, 0.45), (0.36, 0.25)]))

    # Explosions
    t, _ = tvec(0.85)
    n = RNG.normal(0, 1, len(t))
    brown = fft_lowpass(n, 480) * np.exp(-t * 4.5) * 6
    crack = fft_bandpass(n, 500, 2200) * np.exp(-t * 22) * 2
    sub = np.sin(2 * np.pi * (62 - 30 * t) * t) * np.exp(-t * 7)
    save("explosion", brown + crack + sub)

    t, _ = tvec(1.6)
    n = RNG.normal(0, 1, len(t))
    brown = fft_lowpass(n, 360) * np.exp(-t * 2.6) * 8
    crack = fft_bandpass(n, 400, 1800) * np.exp(-t * 12) * 2.5
    sub = np.sin(2 * np.pi * (52 - 20 * t) * t) * np.exp(-t * 4)
    save("explosion_big", echo(brown + crack + sub, [(0.23, 0.4), (0.47, 0.22)]))

    # Cruise missile / rocket launch whoosh
    t, _ = tvec(0.85)
    n = RNG.normal(0, 1, len(t))
    whoosh = fft_bandpass(n, 420, 2400) * (0.35 + 0.65 * np.sin(np.pi * np.minimum(t / 0.85, 1)) ** 2)
    whistle = np.sin(2 * np.pi * np.cumsum(380 + 900 * t) / SR) * 0.14 * np.exp(-t * 3)
    save("missile", whoosh * 1.6 + whistle)

    # Loitering munition swarm launch: pneumatic pop + rising wing hum
    t, _ = tvec(0.75)
    hum = (np.sin(2 * np.pi * np.cumsum(420 + 700 * (t / 0.75)) / SR) * 0.4 +
           0.25 * np.sin(2 * np.pi * np.cumsum(840 + 1400 * (t / 0.75)) / SR)) * np.exp(-t * 2.5)
    puff = fft_bandpass(RNG.normal(0, 1, len(t)), 600, 2600) * np.exp(-t * 9) * 2
    save("lmr_launch", hum + puff)

    # Laser AD shot: FM sweep + ring-mod metallic sheen
    t, _ = tvec(0.3)
    carrier = 2000 * np.exp(-t * 9) + 320
    mod = np.sin(2 * np.pi * 640 * t) * 900 * np.exp(-t * 10)
    ph = 2 * np.pi * np.cumsum(carrier + mod) / SR
    laser = (np.sin(ph) * 0.75 + np.sin(ph * 2.7) * 0.35) * np.exp(-t * 11)
    save("laser", laser)

    # CIWS Gatling burst: tight rapid impulses + metallic ring
    t, _ = tvec(0.36)
    y = np.zeros_like(t)
    for k in range(14):
        start = int(k * 0.021 * SR)
        length = min(int(0.016 * SR), len(t) - start)
        tt = np.arange(length) / SR
        y[start:start + length] += (np.sin(2 * np.pi * 210 * tt) * np.exp(-tt * 250) +
                                    fft_lowpass(RNG.normal(0, 1, length), 2200) * np.exp(-tt * 350) * 3)
    save("ciws", y + fft_lowpass(RNG.normal(0, 1, len(t)), 1400) * 0.25 * np.exp(-t * 10))

    # Quad-rotor drone buzz loop (crossfaded seamless loop)
    t, n = tvec(1.6)
    f0 = 118
    buzz = (np.sin(2 * np.pi * f0 * t) + 0.55 * np.sin(2 * np.pi * 2 * f0 * t) +
            0.32 * np.sin(2 * np.pi * 3 * f0 * t) + 0.18 * np.sin(2 * np.pi * 5 * f0 * t))
    am = 0.65 + 0.35 * np.sin(2 * np.pi * 26 * t)
    buzz *= am * 0.5
    fade = int(SR * 0.05)
    buzz[:fade] *= np.linspace(0, 1, fade)
    buzz[-fade:] *= np.linspace(1, 0, fade)
    save("drone_buzz", buzz, 0.25)

    # EW jamming: frequency-hopping digital noise
    t, _ = tvec(0.9)
    jam = np.zeros_like(t)
    step = int(0.035 * SR)
    for i in range(0, len(t), step):
        f = RNG.uniform(350, 3600)
        tt = np.arange(min(step, len(t) - i)) / SR
        seg = np.sign(np.sin(2 * np.pi * f * tt)) * 0.55 + RNG.normal(0, 0.35, len(tt))
        jam[i:i + len(seg)] = seg
    jam *= (0.5 + 0.5 * np.sin(2 * np.pi * 19 * t)) * np.exp(-t * 1.5)
    save("jam", jam)

    # EMP blast: massive descending sweep + static discharge
    t, _ = tvec(1.2)
    ph = 2 * np.pi * np.cumsum(2600 * np.exp(-t * 3.2) + 55) / SR
    sweep = np.sin(ph) * np.exp(-t * 2.8)
    ring = np.sin(2 * np.pi * 120 * t) * np.sin(2 * np.pi * 47 * t) * np.exp(-t * 2) * 0.5
    crackle = fft_bandpass(RNG.normal(0, 1, len(t)), 1200, 5000) * np.exp(-t * 6) * 2.5
    save("emp", sweep * 1.3 + ring + crackle)

    # Radar ping
    t, _ = tvec(0.7)
    ping = np.sin(2 * np.pi * 2350 * t) * np.exp(-t * 11)
    save("radar_ping", echo(ping, [(0.16, 0.4), (0.32, 0.18)]), 0.5)

    # Base under attack / launch warning siren
    t, _ = tvec(1.15)
    f = np.where((t * 4).astype(int) % 2 == 0, 760, 560)
    ph = 2 * np.pi * np.cumsum(f) / SR
    alarm = np.sin(ph) * 0.8 + np.sin(2 * ph) * 0.25
    alarm *= np.minimum(t * 30, 1) * np.exp(-np.maximum(t - 0.9, 0) * 12)
    save("alarm", alarm, 0.5)

    # Construction complete chime
    t, _ = tvec(0.42)
    ch = np.zeros_like(t)
    for k, freq in enumerate((523.25, 659.25, 783.99, 1046.5)):
        start = k * int(0.075 * SR)
        length = len(ch) - start
        seg_t = np.arange(length) / SR
        seg = np.sin(2 * np.pi * freq * seg_t) * np.exp(-seg_t * 14)
        ch[start:] += seg
    save("build_done", ch, 0.5)

    # Victory / defeat fanfares (original chord sequences)
    def fanfare(notes, dur, bright=True):
        tt = np.zeros(int(SR * dur))
        for off, freq, ln in notes:
            s = int(off * SR)
            ln_n = int(ln * SR)
            seg_t = np.arange(ln_n) / SR
            env = np.minimum(seg_t * 40, 1) * np.exp(-seg_t * (5 if bright else 3))
            wave_s = np.sin(2 * np.pi * freq * seg_t) + 0.35 * np.sin(2 * np.pi * freq * 2 * seg_t)
            tt[s:s + ln_n] += wave_s * env
        return fft_lowpass(tt, 3200)

    save("victory", fanfare([(0, 261.6, 0.25), (0.18, 329.6, 0.25), (0.36, 392.0, 0.25),
                             (0.54, 523.3, 0.8), (0.54, 392.0, 0.8), (0.54, 659.3, 0.8)], 1.6), 0.5)
    save("defeat", fanfare([(0, 293.7, 0.4), (0.34, 261.6, 0.4), (0.68, 220.0, 1.1), (0.68, 164.8, 1.1)], 2.0, False), 0.5)


def make_bgm():
    # Original dark tactical synth loop, 112 BPM, 16 bars in E phrygian-inspired original progression.
    bpm = 112
    beat = 60.0 / bpm
    bars = 16
    total = beat * 4 * bars
    n = int(SR * total)
    music = np.zeros(n)

    # Original chord roots & arpeggio intervals (E minor / C / G / D motif sequence with E phrygian tension)
    prog = [
        (82.41, [1, 1.2, 1.5, 1.8, 1.5, 1.2]),   # E minor color
        (65.41, [1, 1.2, 1.5, 2.0, 1.5, 1.2]),   # C color
        (98.00, [1, 1.25, 1.5, 2.0, 1.5, 1.25]), # G color
        (73.42, [1, 1.2, 1.5, 1.78, 1.5, 1.2]),  # D color
    ]
    step = beat / 2.0
    for bar in range(bars):
        root, arp = prog[bar % len(prog)]
        bar_start = bar * 4 * beat
        # pad chord (2 notes low-level warm detuned saws filtered)
        for pad_mul in (2.0, 3.0):
            s0 = int(bar_start * SR)
            ln = int(4 * beat * SR)
            if s0 + ln <= n:
                tt = np.arange(ln) / SR
                pad = (np.sin(2 * np.pi * root * pad_mul * tt) + 0.5 * np.sin(2 * np.pi * root * pad_mul * 1.004 * tt)) * 0.09
                music[s0:s0 + ln] += pad
        # 8 eighth-note synth arp plucks
        for k in range(8):
            freq = root * arp[k % len(arp)] * (4.0 if bar % 4 >= 2 else 2.0)
            s0 = int((bar_start + k * step) * SR)
            ln = int(step * 0.92 * SR)
            tt = np.arange(ln) / SR
            env = np.minimum(tt * 200, 1) * np.exp(-tt * 16)
            pluck = (np.sin(2 * np.pi * freq * tt) + 0.4 * np.sin(4 * np.pi * freq * tt)) * env * 0.16
            if s0 + ln <= n:
                music[s0:s0 + ln] += pluck
        # kick + hi-hat rhythm (offbeat in second half of each 4-bar phrase)
        for b in range(4):
            ks = int((bar_start + b * beat) * SR)
            ln = int(0.18 * SR)
            tt = np.arange(ln) / SR
            kick = np.sin(2 * np.pi * (110 * np.exp(-tt * 30) + 44) * tt) * np.exp(-tt * 22) * 0.65
            if ks + ln <= n:
                music[ks:ks + ln] += kick
            hs = int((bar_start + (b + 0.5) * beat) * SR)
            hln = int(0.05 * SR)
            ht = np.arange(hln) / SR
            hat = fft_bandpass(RNG.normal(0, 1, hln), 3500, 9000) * np.exp(-ht * 90) * 0.12
            if hs + hln <= n and bar % 2 == 1:
                music[hs:hs + hln] += hat

    # Crossfade loop seam so it loops seamlessly
    xf = int(0.25 * SR)
    ramp = np.linspace(0, 1, xf)
    music[-xf:] = music[-xf:] * (1 - ramp) + music[:xf] * ramp
    music = music[:-xf]
    music = echo(music, [(0.32, 0.18), (0.48, 0.1)])
    music *= np.linspace(0.6, 1.0, len(music))
    save("bgm_loop", music, 0.34)


if __name__ == "__main__":
    make_sfx()
    make_bgm()
    print("DSP audio synthesis complete:", len(list(OUT.glob("*.wav"))), "wav files in", OUT)
