#!/usr/bin/env python3
"""
Original procedural sound & music synthesizer for Iron Frontier (现代战争 RTS).

Every WAV in assets/audio/ is synthesized mathematically from oscillators and
filtered noise — zero third-party recordings or Red Alert sound samples.
Run: python3 tools/generate_audio.py   (requires numpy)
"""

from __future__ import annotations

import math
import os

import numpy as np
import wave

RATE = 32000
OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "audio")
os.makedirs(OUT, exist_ok=True)


def write_wav(name: str, sig: np.ndarray, peak: float = 0.85):
    sig = np.asarray(sig, dtype=np.float64)
    sig = np.tanh(sig * 1.15)
    m = float(np.max(np.abs(sig))) if sig.size else 1.0
    if m > 1e-9:
        sig = sig / m * peak
    data = (np.clip(sig, -1.0, 1.0) * 32767).astype(np.int16)
    path = os.path.join(OUT, name)
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(data.tobytes())
    print(f"  wrote {name:22s} {len(sig)/RATE:5.2f}s")


def t_arr(dur: float) -> np.ndarray:
    return np.arange(int(dur * RATE), dtype=np.float64) / RATE


def noise(dur: float, seed: int = 1) -> np.ndarray:
    return np.random.default_rng(seed).uniform(-1.0, 1.0, int(dur * RATE))


def spec_filter(sig: np.ndarray, lo: float, hi: float) -> np.ndarray:
    n = len(sig)
    freqs = np.fft.rfftfreq(n, 1.0 / RATE)
    spec = np.fft.rfft(sig)
    mask = np.zeros_like(freqs)
    mask[(freqs >= lo) & (freqs <= hi)] = 1.0
    skirt = max(80.0, (hi - lo) * 0.12)
    low_ramp = (freqs >= lo - skirt) & (freqs < lo)
    high_ramp = (freqs > hi) & (freqs <= hi + skirt)
    mask[low_ramp] = 0.5 - 0.5 * np.cos(np.pi * (freqs[low_ramp] - (lo - skirt)) / skirt)
    mask[high_ramp] = 0.5 + 0.5 * np.cos(np.pi * (freqs[high_ramp] - hi) / skirt)
    return np.fft.irfft(spec * mask, n=n)


def env_adsr(dur: float, attack: float, decay: float, sustain: float, release: float) -> np.ndarray:
    n = int(dur * RATE)
    t = np.arange(n) / RATE
    e = np.ones(n) * sustain
    a = max(1, int(attack * RATE))
    d = max(1, int(decay * RATE))
    r = max(1, int(release * RATE))
    e[:a] = np.linspace(0, 1, a)
    end_a = min(n, a + d)
    e[a:end_a] = np.linspace(1, sustain, end_a - a)
    if n > r:
        e[-r:] *= np.linspace(1, 0, r)
    return e


def saw(freq_phase: np.ndarray) -> np.ndarray:
    return 2.0 * ((freq_phase / (2 * math.pi)) % 1.0) - 1.0


def square(freq_phase: np.ndarray) -> np.ndarray:
    return np.sign(np.sin(freq_phase))


def delay_echo(sig: np.ndarray, delays=(0.11, 0.23, 0.37), gains=(0.32, 0.2, 0.1)) -> np.ndarray:
    out = sig.copy()
    for d, g in zip(delays, gains):
        sh = int(d * RATE)
        if sh < len(sig):
            out[sh:] += sig[:-sh] * g
    return out


def phase_from_freq(freq, dur: float) -> np.ndarray:
    n = int(dur * RATE)
    f = np.broadcast_to(np.asarray(freq, dtype=np.float64), (n,))
    return 2 * math.pi * np.cumsum(f) / RATE


def main():
    print("Synthesizing original audio set...")

    t = t_arr(0.09)
    write_wav("ui_click.wav", np.sin(2 * math.pi * 1350 * t) * np.exp(-38 * t) + 0.4 * np.sin(2 * math.pi * 2700 * t) * np.exp(-70 * t), 0.55)

    dur = 0.24
    t = t_arr(dur)
    n1 = spec_filter(noise(dur, 12), 1200, 4200) * np.exp(-45 * t)
    f_tone = np.where(t < 0.07, 1180, np.where(t < 0.14, 1580, 2050))
    tone = np.sin(phase_from_freq(f_tone, dur)) * ((t > 0.05) & (t < 0.19)) * 0.45
    sq_end = spec_filter(noise(dur, 13), 1500, 3800) * ((t > 0.19) & (t < 0.23)) * 0.25
    write_wav("radio_ack.wav", n1 * 0.6 + tone + sq_end, 0.6)

    dur = 0.95
    t = t_arr(dur)
    f_hyd = 140 + 220 * np.sin(np.clip(t / 0.55, 0, 1) * math.pi * 0.5)
    hyd = (saw(phase_from_freq(f_hyd, dur)) * 0.25 + np.sin(phase_from_freq(f_hyd * 2.5, dur)) * 0.15) * np.exp(-2.2 * t)
    hiss = spec_filter(noise(dur, 21), 900, 6000) * np.exp(-5.0 * np.maximum(0, t - 0.12)) * (t > 0.1)
    thud = np.sin(phase_from_freq(90 * np.exp(-t * 4) + 32, dur)) * np.exp(-14 * np.maximum(0, t - 0.42)) * (t > 0.42)
    lock = spec_filter(noise(dur, 22), 300, 2500) * np.exp(-40 * np.maximum(0, t - 0.42)) * (t > 0.42)
    write_wav("deploy.wav", delay_echo(hyd + hiss * 0.5 + thud * 1.6 + lock), 0.85)

    dur = 0.42
    t = t_arr(dur)
    f_tool = 180 + 900 * np.clip(t / 0.35, 0, 1)
    tool = saw(phase_from_freq(f_tool, dur)) * 0.18 * np.exp(-3 * t)
    clank = (np.sin(2 * math.pi * 420 * t) + 0.6 * np.sin(2 * math.pi * 1130 * t) + 0.4 * np.sin(2 * math.pi * 1890 * t)) * np.exp(-26 * t)
    write_wav("build_start.wav", tool + clank * 0.8 + spec_filter(noise(dur, 31), 300, 3000) * np.exp(-35 * t) * 0.4, 0.7)

    dur = 0.78
    t = t_arr(dur)
    latch = np.sin(2 * math.pi * 520 * t) * np.exp(-45 * t) * 0.7
    chord_t = np.maximum(0, t - 0.08)
    env = np.where(t > 0.08, np.exp(-4.5 * chord_t), 0.0)
    chord = (np.sin(2 * math.pi * 293.66 * chord_t) + np.sin(2 * math.pi * 440.0 * chord_t) * 0.8 + np.sin(2 * math.pi * 587.33 * chord_t) * 0.65) * env
    write_wav("build_complete.wav", delay_echo(latch + chord * 0.45, (0.14, 0.29), (0.25, 0.12)), 0.75)

    dur = 0.26
    t = t_arr(dur)
    sig = (np.sin(2 * math.pi * 880 * t) * (t < 0.08) + np.sin(2 * math.pi * 1320 * t) * ((t > 0.11) & (t < 0.23))) * np.exp(-8 * t)
    write_wav("train_done.wav", sig, 0.6)

    dur = 0.78
    t = t_arr(dur)
    crack = spec_filter(noise(dur, 41), 1200, 9000) * np.exp(-120 * t)
    body_f = 36 + 170 * np.exp(-28 * t)
    body = np.sin(phase_from_freq(body_f, dur)) * np.exp(-9.0 * t)
    blast = spec_filter(noise(dur, 60 + 42), 60, 950) * np.exp(-8.5 * t)
    breech = np.sin(2 * math.pi * 720 * t) * np.exp(-55 * np.maximum(0, t - 0.11)) * (t > 0.11) * 0.25
    write_wav("cannon.wav", delay_echo(crack * 1.4 + body * 1.8 + blast * 1.6 + breech, (0.16, 0.31), (0.28, 0.14)), 0.9)

    dur = 0.42
    t = t_arr(dur)
    f = 2600 * np.exp(-7.5 * t) + 180
    laser = np.sin(phase_from_freq(f, dur) + 2.5 * np.sin(2 * math.pi * f * 0.5 * t)) * np.exp(-7 * t)
    sizzle = spec_filter(noise(dur, 51), 2500, 8000) * np.exp(-14 * t) * 0.5
    write_wav("laser.wav", laser + sizzle, 0.75)

    dur = 0.9
    t = t_arr(dur)
    ign = spec_filter(noise(dur, 61), 80, 4000) * np.exp(-45 * t) * 1.2
    f_formant = 420 + 1600 * np.clip(t / 0.4, 0, 1)
    roar = spec_filter(noise(dur, 62), 200, 3800) * (0.65 + 0.35 * np.sin(phase_from_freq(f_formant, dur))) * np.exp(-3.6 * t)
    whistle = np.sin(phase_from_freq(500 + 1200 * t, dur)) * np.exp(-6 * t) * 0.14
    write_wav("missile.wav", delay_echo(ign + roar * 1.3 + whistle, (0.13,), (0.2,)), 0.85)

    dur = 0.55
    t = t_arr(dur)
    sig = np.zeros_like(t)
    for i in range(14):
        onset = i * 0.028
        dt = np.maximum(0, t - onset)
        pulse = (np.sin(2 * math.pi * 150 * dt) * np.exp(-95 * dt) + spec_filter(noise(dur, 70 + i), 400, 5000) * np.exp(-180 * dt)) * (t >= onset)
        sig += pulse
    write_wav("ciws.wav", sig, 0.82)

    dur = 1.35
    t = t_arr(dur)
    sub = np.sin(phase_from_freq(24 + 62 * np.exp(-10 * t), dur)) * np.exp(-4.5 * t) * 1.5
    rumble = spec_filter(noise(dur, 81), 30, 420) * np.exp(-3.4 * t) * 2.2
    crackle = np.zeros_like(t)
    rnd = np.random.default_rng(82)
    for _ in range(38):
        st = rnd.uniform(0.02, 0.8)
        idx = int(st * RATE)
        ln = min(len(t) - idx, int(0.025 * RATE))
        crackle[idx:idx + ln] += noise(0.025, int(rnd.integers(1000, 9999))) * np.exp(-np.linspace(0, 5, ln)) * rnd.uniform(0.3, 0.9)
    crackle = spec_filter(crackle, 600, 5000)
    write_wav("explosion.wav", delay_echo(sub + rumble + crackle * 0.6, (0.19, 0.34), (0.26, 0.15)), 0.95)

    dur = 2.3
    t = t_arr(dur)
    sub = np.sin(phase_from_freq(20 + 50 * np.exp(-7 * t), dur)) * np.exp(-2.6 * t) * 1.8
    rumble = spec_filter(noise(dur, 91), 25, 360) * np.exp(-2.2 * t) * 2.4
    metal = (np.sin(2 * math.pi * 310 * t) + 0.6 * np.sin(2 * math.pi * 475 * t)) * np.exp(-5 * t) * 0.18
    write_wav("explosion_big.wav", delay_echo(sub + rumble + metal, (0.23, 0.48, 0.8), (0.35, 0.22, 0.12)), 0.95)

    dur = 0.95
    t = t_arr(dur)
    f_alt = np.where(((t * 4) % 1.0) < 0.5, 520.0, 780.0)
    ph = phase_from_freq(f_alt, dur)
    sig = (np.sin(ph) + 0.4 * np.sin(2 * ph) + 0.2 * saw(ph * 2)) * env_adsr(dur, 0.03, 0.05, 0.85, 0.12)
    write_wav("alert.wav", sig, 0.7)

    dur = 0.7
    t = t_arr(dur)
    f_jam = 300 + 260 * np.sin(2 * math.pi * 9 * t) + 180 * np.sin(2 * math.pi * 23 * t)
    buzz = square(phase_from_freq(f_jam, dur)) * 0.35 + saw(phase_from_freq(f_jam * 1.5, dur)) * 0.3
    static = spec_filter(noise(dur, 101), 800, 6500) * 0.45
    am = 0.5 + 0.5 * np.sin(2 * math.pi * 18 * t)
    write_wav("jam.wav", (buzz + static) * am * env_adsr(dur, 0.04, 0.05, 0.8, 0.15), 0.62)

    dur = 2.0
    t = t_arr(dur)
    charge = np.sin(phase_from_freq(180 + 1400 * (t / 0.9) ** 2, dur)) * np.exp(-np.maximum(0, t - 0.85) * 40) * np.clip(t / 0.85, 0, 1) * 0.5
    boom_t = np.maximum(0, t - 0.88)
    boom = np.sin(phase_from_freq(22 + 70 * np.exp(-5 * boom_t), dur)) * np.exp(-2.8 * boom_t) * (t > 0.88) * 1.8
    boom_n = spec_filter(noise(dur, 111), 40, 2400) * np.exp(-3.2 * boom_t) * (t > 0.88) * 1.5
    write_wav("strike.wav", delay_echo(charge + boom + boom_n, (0.2, 0.44), (0.35, 0.2)), 0.95)

    dur = 3.2
    t = t_arr(dur)
    sig = np.zeros_like(t)
    notes = [
        (0.00, 0.34, [146.83, 220.0, 293.66]),
        (0.34, 0.30, [174.61, 261.63, 349.23]),
        (0.64, 0.30, [130.81, 196.0, 261.63]),
        (0.94, 1.80, [146.83, 220.0, 293.66, 369.99]),
    ]
    for start, length, freqs in notes:
        dt = np.maximum(0, t - start)
        mask = (t >= start) & (t < start + length)
        e = env_adsr(dur, 0.03, 0.1, 0.75, 0.2) * np.exp(-np.maximum(0, t - (start + length - 0.15)) * 5)
        for f0 in freqs:
            for det in (0.994, 1.0, 1.006):
                raw = saw(2 * math.pi * f0 * det * dt) * 0.11 + np.sin(2 * math.pi * f0 * dt) * 0.12
                sig += raw * mask * e
    sig = spec_filter(sig, 80, 3800)
    write_wav("victory.wav", delay_echo(sig, (0.22, 0.45, 0.68), (0.3, 0.18, 0.1)), 0.85)

    dur = 3.0
    t = t_arr(dur)
    sig = np.zeros_like(t)
    for start, freqs in [(0.0, [196.0, 293.66, 349.23]), (0.75, [174.61, 261.63, 311.13]), (1.5, [146.83, 220.0, 293.66])]:
        dt = np.maximum(0, t - start)
        mask = t >= start
        e = env_adsr(dur, 0.05, 0.2, 0.7, 0.6) * np.exp(-np.maximum(0, t - start - 0.4) * 1.4)
        for f0 in freqs:
            sig += (saw(2 * math.pi * f0 * dt) * 0.1 + np.sin(2 * math.pi * f0 * 0.5 * dt) * 0.14) * mask * e
    write_wav("defeat.wav", delay_echo(spec_filter(sig, 50, 2600), (0.3, 0.6), (0.3, 0.15)), 0.82)

    # Seamless 32-second tactical ambient/electronic music loop (120 BPM)
    dur = 32.0
    n = int(dur * RATE)
    t = np.arange(n) / RATE
    music = np.zeros(n, dtype=np.float64)
    chords = [
        [73.42, 110.0, 146.83, 174.61, 220.0],
        [58.27, 116.54, 174.61, 220.0, 293.66],
        [49.00, 98.0, 146.83, 174.61, 233.08],
        [55.00, 110.0, 164.81, 220.0, 293.66],
    ]
    for idx, chord in enumerate(chords):
        start = idx * 8.0
        end = start + 8.0
        mask = (t >= start) & (t < end)
        local_t = t - start
        fade = np.minimum(1.0, np.minimum(local_t / 1.2, np.maximum(0.0, (end - t) / 1.2)))
        for j, f0 in enumerate(chord):
            detune = 1.0 + (j - 2) * 0.0012
            pad = np.sin(2 * math.pi * f0 * detune * t) + 0.3 * np.sin(2 * math.pi * f0 * 2 * t)
            lfo = 0.75 + 0.25 * np.sin(2 * math.pi * 0.25 * t + j)
            music += pad * lfo * fade * 0.055 * mask

    step_dur = 0.125
    roots = [73.42, 58.27, 49.00, 55.00]
    pattern = [0, 0, 12, 0, 7, 0, 12, 10, 0, 0, 12, 7, 0, 10, 7, 12]
    for step in range(int(dur / step_dur)):
        start = step * step_dur
        bar_group = int(start // 8.0) % 4
        root = roots[bar_group]
        semis = pattern[step % len(pattern)]
        freq = root * (2 ** (semis / 12.0))
        idx0 = int(start * RATE)
        ln = int(0.11 * RATE)
        tt = np.arange(ln) / RATE
        env = np.exp(-tt * 22.0) * np.minimum(1.0, tt / 0.004)
        note = (saw(2 * math.pi * freq * tt) * 0.35 + np.sin(2 * math.pi * freq * 0.5 * tt) * 0.5) * env
        note = spec_filter(note, 35, 900)
        end_i = min(n, idx0 + ln)
        music[idx0:end_i] += note[:end_i - idx0] * 0.28

    for beat in range(64):
        start = beat * 0.5
        idx0 = int(start * RATE)
        ln = int(0.18 * RATE)
        tt = np.arange(ln) / RATE
        if beat % 2 == 0:
            kick = np.sin(phase_from_freq(38 + 90 * np.exp(-35 * tt), 0.18)) * np.exp(-16 * tt) * 0.32
            end_i = min(n, idx0 + ln)
            music[idx0:end_i] += kick[:end_i - idx0]
        hs = int((start + 0.25) * RATE)
        hln = int(0.03 * RATE)
        hat = spec_filter(noise(0.03, 500 + beat), 6000, 12000) * np.exp(-np.linspace(0, 6, hln)) * 0.05
        music[hs:hs + hln] += hat

    for ping_t in (2.0, 10.0, 18.0, 26.0):
        p0 = int(ping_t * RATE)
        pln = int(1.2 * RATE)
        tt = np.arange(pln) / RATE
        ping = (np.sin(2 * math.pi * 880 * tt) + 0.25 * np.sin(2 * math.pi * 1760 * tt)) * np.exp(-4.5 * tt) * 0.045
        for echo_d, g in [(0.0, 1.0), (0.375, 0.55), (0.75, 0.3), (1.125, 0.16)]:
            s0 = p0 + int(echo_d * RATE)
            if s0 + pln <= n:
                music[s0:s0 + pln] += ping * g

    music = spec_filter(music, 30, 5500)
    fade_n = int(0.25 * RATE)
    ramp = np.linspace(0, 1, fade_n)
    blended = music[:-fade_n].copy()
    blended[:fade_n] = music[-fade_n:] * (1 - ramp) + music[:fade_n] * ramp
    write_wav("ambient.wav", blended, 0.48)


if __name__ == "__main__":
    main()
