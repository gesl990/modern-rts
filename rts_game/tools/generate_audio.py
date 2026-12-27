#!/usr/bin/env python3
"""Generate original procedural sound effects for Iron Frontier (no third-party samples)."""

import math
import os
import random
import struct
import wave

RATE = 22050
OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "audio")
os.makedirs(OUT, exist_ok=True)


def write_wav(name, samples, gain=0.7):
    peak = max(1e-9, max(abs(s) for s in samples))
    out = []
    for s in samples:
        v = int(max(-1.0, min(1.0, s / peak * gain)) * 32767)
        out.append(v)
    path = os.path.join(OUT, name)
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(struct.pack("<%dh" % len(out), *out))
    print("wrote", name, len(samples) / RATE, "s")


def tone(dur, fn, fade=0.01):
    n = int(dur * RATE)
    out = []
    for i in range(n):
        t = i / RATE
        env = 1.0
        if t < fade:
            env = t / fade
        if dur - t < fade:
            env = (dur - t) / fade
        out.append(fn(t / dur, t) * env)
    return out


def noise_env(dur, seed=1, decay=4.0, lowpass=0.08, freq_mix=0.0):
    rnd = random.Random(seed)
    n = int(dur * RATE)
    out = []
    last = 0.0
    for i in range(n):
        t = i / n
        raw = rnd.uniform(-1.0, 1.0)
        last += (raw - last) * lowpass
        out.append(last * math.exp(-decay * t) + math.sin(2 * math.pi * freq_mix * i / RATE) * 0.3 * math.exp(-decay * t))
    return out


write_wav("ui_click.wav", tone(0.08, lambda u, t: math.sin(2 * math.pi * 900 * t) * (1 - u)))
write_wav(
    "deploy.wav",
    tone(0.55, lambda u, t: math.sin(2 * math.pi * (120 + 500 * u) * t) * (1 - u) + 0.4 * math.sin(2 * math.pi * 55 * t)),
)
write_wav(
    "build_start.wav",
    tone(0.22, lambda u, t: math.sin(2 * math.pi * 300 * t) * math.exp(-6 * u))
    + noise_env(0.22, 2, 8.0, 0.12, 180.0),
)
write_wav(
    "build_complete.wav",
    tone(
        0.55,
        lambda u, t: math.sin(2 * math.pi * 440 * t) * 0.4
        + math.sin(2 * math.pi * 554.4 * t) * 0.3
        + math.sin(2 * math.pi * 659.2 * t) * 0.25,
    ),
)
write_wav("train_done.wav", tone(0.22, lambda u, t: math.sin(2 * math.pi * (660 + 220 * u) * t) * (1 - u)))
write_wav("cannon.wav", noise_env(0.5, 3, 7.0, 0.06, 95.0))
write_wav(
    "laser.wav",
    tone(0.28, lambda u, t: math.sin(2 * math.pi * (1600 - 900 * u) * t) * (1 - u) + 0.2 * math.sin(2 * math.pi * 3000 * t)),
)
write_wav("missile.wav", noise_env(0.45, 4, 3.0, 0.04, 220.0))
write_wav("explosion.wav", noise_env(0.95, 5, 5.5, 0.035, 60.0))
write_wav(
    "alert.wav",
    tone(0.6, lambda u, t: math.sin(2 * math.pi * (720 if int(u * 6) % 2 == 0 else 480) * t) * (1 - 0.25 * u)),
)
write_wav(
    "victory.wav",
    tone(
        1.3,
        lambda u, t: math.sin(2 * math.pi * (392 + 196 * u) * t) * 0.4
        + math.sin(2 * math.pi * (523 + 262 * u) * t) * 0.3
        + math.sin(2 * math.pi * (659 + 330 * u) * t) * 0.2,
    ),
)
write_wav(
    "defeat.wav",
    tone(1.2, lambda u, t: math.sin(2 * math.pi * (330 - 160 * u) * t) * 0.5 + math.sin(2 * math.pi * 110 * t) * 0.3),
)
# Ambient loop: slow, low drone.
write_wav(
    "ambient.wav",
    tone(
        6.0,
        lambda u, t: 0.3 * math.sin(2 * math.pi * 55 * t)
        + 0.2 * math.sin(2 * math.pi * 82.4 * t + 0.5)
        + 0.12 * math.sin(2 * math.pi * 110 * t) * (0.5 + 0.5 * math.sin(2 * math.pi * 0.15 * t)),
        fade=0.5,
    ),
    gain=0.35,
)
