"""Renders the scene the player hears to pick "Seu volume", and encodes it for the interface.

Everything in it is synthesized here, so there is nothing to license: music (harp, strings, bass
and drums), rain, someone walking by and a distant explosion. It loops without a seam, because
every sound that rings past the end wraps around to the beginning.

The recording is exactly SCENE_LUFS loud, as loud as the loudest "Seu volume" the player can
pick, and the interface only turns it down from there. `apps/ui/src/lib/scene.svelte.ts` holds
the same number.

Usage: python tools/scene/scene.py   (needs numpy, scipy and ffmpeg)
"""

import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import lfilter

RATE = 48_000
SCENE_LUFS = -11.5
PEAK_DB = -1.5
OUTPUT = Path(__file__).parents[2] / "apps/ui/src/assets/cena.ogg"

BEAT = 0.75  # 80 beats per minute
BAR = 4 * BEAT
CHORDS = [  # A minor, F, C, G, D minor, E: the last one leads back to the first
    [57, 60, 64, 69],
    [53, 57, 60, 65],
    [55, 60, 64, 67],
    [55, 59, 62, 67],
    [57, 62, 65, 69],
    [56, 59, 64, 68],
]
BASS = [33, 41, 36, 43, 38, 40]
# How much of the band plays in each bar: it begins with the rain, the steps and a harp, and grows.
BAND = [0.0, 0.3, 0.7, 0.9, 1.0, 1.0]
LENGTH = round(len(CHORDS) * BAR * RATE)

rng = np.random.default_rng(7)


def seconds(duration: float) -> np.ndarray:
    return np.arange(round(duration * RATE)) / RATE


def pitch(note: float) -> float:
    return 440.0 * 2 ** ((note - 69) / 12)


def silence() -> np.ndarray:
    return np.zeros((2, LENGTH))


def add(track: np.ndarray, sound: np.ndarray, at: float, gain: float = 1.0, pan: float = 0.0) -> None:
    """Puts a mono sound on a stereo track, wrapping what rings past the end (pan: -1 to 1)."""
    angle = (pan + 1) * np.pi / 4
    start = round(at * RATE)
    positions = (start + np.arange(len(sound))) % LENGTH
    for channel, level in enumerate((np.cos(angle), np.sin(angle))):
        np.add.at(track[channel], positions, sound * gain * level)


def band(sound: np.ndarray, low: float, high: float, order: int = 2) -> np.ndarray:
    """A zero-phase band-pass over the whole loop, so it has no seam either."""
    frequency = np.fft.rfftfreq(sound.shape[-1], 1 / RATE)
    with np.errstate(divide="ignore"):
        shape = 1 / np.sqrt(1 + (frequency / high) ** (2 * order))
        shape *= 1 / np.sqrt(1 + np.where(frequency > 0, low / np.maximum(frequency, 1e-9), np.inf) ** (2 * order))
    return np.fft.irfft(np.fft.rfft(sound) * shape, sound.shape[-1])


def reverb(track: np.ndarray, length: float, brightness: float) -> np.ndarray:
    """A room: the track convolved, around the loop, with noise that dies away."""
    t = seconds(length)
    room = np.zeros((2, LENGTH))
    for channel in range(2):
        tail = rng.standard_normal(len(t)) * np.exp(-6.9 * t / length)
        tail[: round(0.012 * RATE)] = 0
        room[channel, : len(t)] = tail
    room = band(room, 120, brightness)
    room /= np.sqrt((room**2).sum(axis=1, keepdims=True))
    return np.fft.irfft(np.fft.rfft(track) * np.fft.rfft(room), LENGTH)


# ----- Music --------------------------------------------------------------------------------------


def string(note: float, duration: float, damping: float, brightness: float) -> np.ndarray:
    """A plucked string (Karplus-Strong): a burst of noise circulating in a tuned delay line."""
    period = RATE / pitch(note)
    whole = int(period - 0.5)
    fraction = period - 0.5 - whole
    burst = rng.uniform(-1, 1, whole)
    burst = lfilter([brightness], [1, brightness - 1], burst)
    burst -= burst.mean()
    excitation = np.zeros(round(duration * RATE))
    excitation[:whole] = burst
    # y[n] = x[n] + d * (average of the two samples one period ago, at a fractional position)
    feedback = np.zeros(whole + 3)
    feedback[0] = 1
    feedback[whole] -= damping * 0.5 * (1 - fraction)
    feedback[whole + 1] -= damping * 0.5
    feedback[whole + 2] -= damping * 0.5 * fraction
    sound = lfilter([1], feedback, excitation)
    fade = round(0.05 * RATE)
    sound[-fade:] *= np.linspace(1, 0, fade)
    return sound / np.abs(sound).max()


def harp() -> np.ndarray:
    track = silence()
    pattern = [0, 2, 1, 3, 2, 3, 1, 2]
    for bar, chord in enumerate(CHORDS):
        for step, voice in enumerate(pattern):
            at = bar * BAR + step * BEAT / 2 + rng.normal(0, 0.004)
            loud = (1.0 if step % 4 == 0 else 0.72) * rng.uniform(0.9, 1.05)
            add(track, string(chord[voice] + 12, 2.4, 0.996, 0.55), at % (LENGTH / RATE), loud, -0.5 + 0.28 * voice)
    return track


def bass() -> np.ndarray:
    track = silence()
    for bar, note in enumerate(BASS):
        for beat, loud in ((0, 1.0), (1.5, 0.6), (2, 0.8)):
            add(track, string(note, 1.9, 0.994, 0.18), bar * BAR + beat * BEAT, loud * BAND[bar])
    return track


def strings() -> np.ndarray:
    track = silence()
    t = seconds(BAR + 1.2)
    swell = np.clip(t / 0.7, 0, 1) ** 1.5 * np.clip((BAR + 1.2 - t) / 1.2, 0, 1) ** 1.5
    for bar, chord in enumerate(CHORDS):
        for voice, note in enumerate(chord):
            for player in range(6):
                vibrato = 0.0035 * np.sin(2 * np.pi * rng.uniform(4.8, 5.8) * t + rng.uniform(0, 6))
                frequency = pitch(note) * 2 ** (rng.normal(0, 5) / 1200) * (1 + vibrato)
                phase = np.cumsum(frequency) / RATE + rng.uniform()
                bow = sum(np.sin(2 * np.pi * k * phase) / k**1.25 for k in range(1, 12))
                add(track, bow * swell, bar * BAR, 0.16 * (0.25 + 0.75 * BAND[bar]), rng.uniform(-0.8, 0.8))
    return band(track, 180, 3200)


def drums() -> np.ndarray:
    track = silence()
    t = seconds(0.9)
    kick = np.sin(2 * np.pi * np.cumsum(46 + 90 * np.exp(-t / 0.028)) / RATE) * np.exp(-t / 0.2)
    kick[: round(0.004 * RATE)] += rng.uniform(-0.5, 0.5, round(0.004 * RATE))
    tom = np.sin(2 * np.pi * np.cumsum(88 + 40 * np.exp(-t / 0.05)) / RATE) * np.exp(-t / 0.26)
    noise = rng.standard_normal(len(t))
    snare = band(noise, 900, 7500) * np.exp(-t / 0.09) * 1.4 + 0.5 * np.sin(2 * np.pi * 186 * t) * np.exp(-t / 0.07)
    shaker = band(noise, 5200, 13_000) * np.exp(-((t - 0.02) ** 2) / 0.0004)
    for bar in range(2, len(CHORDS)):
        start = bar * BAR
        for beat, loud in ((0, 1.0), (1.75, 0.5), (2.5, 0.75)):
            add(track, kick, start + beat * BEAT, 1.1 * loud)
        for beat in (1, 3):
            add(track, snare, start + beat * BEAT, 0.34, 0.08)
        for step in range(16):
            add(track, shaker, start + step * BEAT / 4, (0.11 if step % 4 == 2 else 0.06) * rng.uniform(0.8, 1.2), 0.35)
        if bar % 3 == 2:
            for step, loud in enumerate((0.5, 0.6, 0.75, 0.9)):
                add(track, tom, start + (3 + step / 4) * BEAT, loud, -0.4 + 0.25 * step)
    return track


# ----- The world ----------------------------------------------------------------------------------


def rain() -> np.ndarray:
    track = band(rng.standard_normal((2, LENGTH)), 500, 6500, order=1)
    t = np.arange(LENGTH) / LENGTH
    track *= 1 + 0.22 * np.sin(2 * np.pi * (2 * t + 0.1)) + 0.12 * np.sin(2 * np.pi * (5 * t + 0.4))
    track /= track.std()
    for _ in range(900):  # drops that land close by
        ring = seconds(rng.uniform(0.004, 0.014))
        drop = np.sin(2 * np.pi * rng.uniform(1800, 5200) * ring) * np.exp(-ring / 0.0025)
        add(track, drop, rng.uniform(0, LENGTH / RATE), rng.exponential(2.2), rng.uniform(-1, 1))
    return track


def footsteps() -> np.ndarray:
    """Someone walks from the left to the right, on wet gravel."""
    track = silence()
    steps = 15
    for step in range(steps):
        t = seconds(0.22)
        heel = band(rng.standard_normal(len(t)), 70, 380) * np.exp(-t / 0.024)
        grains = np.zeros(len(t))
        for _ in range(70):
            at = int(min(rng.gamma(2.0, 0.026), 0.2) * RATE)
            size = min(round(rng.uniform(0.001, 0.004) * RATE), len(t) - at)
            grains[at : at + size] += rng.standard_normal(size) * rng.exponential(1.0) * np.linspace(1, 0, size)
        crunch = band(grains, 900, 6800)
        sound = 2.2 * heel / np.abs(heel).max() + 1.0 * crunch / np.abs(crunch).max()
        nearness = np.sin(np.pi * (step + 1) / (steps + 1))
        loud = (0.35 + 0.65 * nearness) * rng.uniform(0.85, 1.1)
        add(track, sound, 0.4 + step * 0.54 + rng.normal(0, 0.012), loud, -0.85 + 1.7 * step / (steps - 1))
    return track


def explosion() -> np.ndarray:
    track = silence()
    t = seconds(4.5)
    blast = band(np.cumsum(rng.standard_normal(len(t))), 28, 170) * (1 - np.exp(-t / 0.012)) * np.exp(-t / 0.85)
    crack = band(rng.standard_normal(len(t)), 120, 1100) * (1 - np.exp(-t / 0.004)) * np.exp(-t / 0.16)
    sound = blast / np.abs(blast).max() + 0.55 * crack / np.abs(crack).max()
    for delay, loud in ((0.0, 1.0), (0.34, 0.35), (0.71, 0.2)):  # the hills answer
        add(track, sound, 12.0 + delay, loud, 0.45)
    return track


# ----- Mix ----------------------------------------------------------------------------------------


def biquad(sound: np.ndarray, b: list[float], a: list[float]) -> np.ndarray:
    """Filters a loop: the first pass only warms the filter up."""
    return lfilter(b, a, np.concatenate([sound, sound], axis=1), axis=1)[:, sound.shape[1] :]


def loudness(track: np.ndarray) -> float:
    """Integrated loudness in LUFS (ITU-R BS.1770-4), for 48 kHz stereo."""
    weighted = biquad(track, [1.53512485958697, -2.69169618940638, 1.19839281085285], [1, -1.69065929318241, 0.73248077421585])
    weighted = biquad(weighted, [1.0, -2.0, 1.0], [1, -1.99004745483398, 0.99007225036621])
    size, hop = round(0.4 * RATE), round(0.1 * RATE)
    around = np.concatenate([weighted, weighted[:, :size]], axis=1)
    power = np.array([(around[:, at : at + size] ** 2).mean(axis=1).sum() for at in range(0, LENGTH, hop)])
    level = -0.691 + 10 * np.log10(np.maximum(power, 1e-12))
    kept = power[level > -70]
    gate = -0.691 + 10 * np.log10(kept.mean()) - 10
    return float(-0.691 + 10 * np.log10(power[level > gate].mean()))


def limit(track: np.ndarray) -> np.ndarray:
    """Keeps the peaks under PEAK_DB, turning down just around them, as games do."""
    ceiling = 10 ** (PEAK_DB / 20)
    need = np.minimum(1, ceiling / np.maximum(np.abs(track).max(axis=0), 1e-9))
    ahead = round(0.004 * RATE)
    around = np.concatenate([need[-LENGTH // 4 :], need, need[: 4 * ahead]])
    for shift in (1, 2, 4, 8, 16, 32, 64, ahead - 127):  # the lowest of the next 4 ms
        around[:-shift] = np.minimum(around[:-shift], around[shift:])
    release = np.exp(-1 / (0.09 * RATE))
    gain = np.empty_like(around)
    held = 1.0
    for index, wanted in enumerate(around):
        held = min(wanted, 1 - (1 - held) * release)
        gain[index] = held
    kernel = np.hanning(2 * ahead + 1)
    gain = np.convolve(gain, kernel / kernel.sum(), mode="same")
    return np.clip(track * gain[LENGTH // 4 : LENGTH // 4 + LENGTH], -ceiling, ceiling)


def at_level(track: np.ndarray, lufs: float) -> np.ndarray:
    return track * 10 ** ((lufs - loudness(track)) / 20)


def mix() -> np.ndarray:
    """Every part at the loudness it should have in the scene, relative to the others."""
    parts = {
        "harp": (at_level(harp(), -19), 0.32),
        "strings": (at_level(strings(), -23), 0.45),
        "bass": (at_level(bass(), -22), 0.05),
        "drums": (at_level(drums(), -19), 0.14),
        "rain": (at_level(rain(), -31), 0.0),
        "footsteps": (at_level(footsteps(), -21), 0.10),
        "explosion": (at_level(explosion(), -15), 0.40),
    }
    dry = sum(track for track, _ in parts.values())
    sent = sum(track * send for track, send in parts.values())
    scene = dry + reverb(sent, 1.9, 5200)
    drive = SCENE_LUFS - loudness(scene)
    for _ in range(12):  # limiting takes a little loudness away, so it closes in on the target
        mastered = limit(scene * 10 ** (drive / 20))
        drive += SCENE_LUFS - loudness(mastered)
    return mastered


def main() -> None:
    scene = mix()
    peak = 20 * np.log10(np.abs(scene).max())
    print(f"{LENGTH / RATE:.2f} s, {loudness(scene):.2f} LUFS, peak {peak:.2f} dBFS")
    wav = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(tempfile.mkdtemp()) / "scene.wav"
    wavfile.write(wav, RATE, np.round(scene.T * 32767).astype(np.int16))
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    encode = ["ffmpeg", "-y", "-loglevel", "error", "-i", str(wav), "-map_metadata", "-1"]
    subprocess.run([*encode, "-c:a", "libopus", "-b:a", "112k", str(OUTPUT)], check=True)
    print(f"{OUTPUT.name}: {OUTPUT.stat().st_size / 1024:.0f} KB")


if __name__ == "__main__":
    main()
