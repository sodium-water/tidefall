"""Re-render the game's sound effects with earshot (offline; the game only ships the .ogg files).

Run with the earshot venv:  <earshot>/.venv/Scripts/python.exe -I tools/sfx/render.py [name ...]
Needs ffmpeg on PATH. Writes assets/sfx/*.ogg (mono, 32 kHz Vorbis). With names, renders only those.
"""
import subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parent.parent / "assets" / "sfx"
SR = "32000"
LOOP = True  # ambience loop: rendered at a lower bitrate


def R(n):
    return ["--recipe", str(HERE / f"{n}.recipe.json")]


# name: (earshot args, ffmpeg audio filter or None, variations[, LOOP])
SOUNDS = {
    # footsteps
    "step_rock":      (["--sound", "step/concrete"], "highpass=f=60,lowpass=f=7000", 3),
    "step_dirt":      (["--sound", "step/mud"], "highpass=f=50", 3),
    "step_board":     (R("board"), None, 3),
    "step_wood":      (["--sound", "step/floorboard"], "highpass=f=50", 3),
    "step_stairs":    (R("stairs"), None, 3),
    "step_puddle":    (["--sound", "step/puddle"], None, 3),
    "wade_loop":      (R("wade"), None, 1, LOOP),
    "body_fall":      (R("ragdoll"), None, 2),
    # water
    "ocean_splash":   (["--sound", "splash/big"], None, 2),
    "underwater":     (["--sound", "underwater/deep"], "lowpass=f=1400", 1, LOOP),
    # weather
    "thunder_out":    (["--sound", "thunder/crack"], None, 2),
    "thunder_far":    (["--sound", "thunder/roll"], None, 1),
    "thunder_in":     (["--sound", "thunder/crack"], "lowpass=f=320,lowpass=f=320,volume=2.2", 1),
    "rain_out":       (["--sound", "rain/street"], None, 1, LOOP),
    "wind_out":       (["--sound", "wind/gale"], None, 1, LOOP),
    "wind_soft":      (["--sound", "wind/open"], "lowpass=f=1200", 1, LOOP),
    "interior":       (R("creaks"), None, 1, LOOP),
    # horror
    "heartbeat":      (["--sound", "heart/beat"], "atrim=0:0.5,afade=t=out:st=0.38:d=0.12", 1),
    "panic_breath":   (["--sound", "breath/pant"], None, 1, LOOP),
    "abyssal_groan":  (R("groan"), None, 2),
    "stalker_growl":  (R("stalker_growl"), None, 2),
    "stalker_scream": (R("stalker_scream"), None, 1),
    "lev_call":       (R("lev_call"), None, 2),
    "lev_roar":       (R("lev_roar"), None, 1),
    "far_steps":      (R("upstairs"), None, 2),
    "far_metal":      (R("metal_far"), None, 2),
    "far_door":       (["--sound", "door/creak"], "lowpass=f=1500,volume=0.8", 1),
    # gear and UI
    "scooter_motor":  (R("motor"), None, 1, LOOP),
    "sonar_ping":     (R("sonar"), None, 1),
    "light_click":    (["--sound", "switch/light"], None, 1),
    "item_switch":    (["--sound", "cloth/rustle"], "atrim=0:0.4,afade=t=out:st=0.3:d=0.1", 1),
    "menu_click":     (["--sound", "click/soft"], None, 1),
}


def run(cmd):
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(f"failed: {' '.join(cmd)}\n{r.stderr[-2000:]}")


def render(job):
    name, i, n, args, af, loop = job
    with tempfile.TemporaryDirectory() as tmp:
        wav = Path(tmp) / "x.wav"
        run([sys.executable, "-m", "earshot", "make", *args, "--seed", str(i * 7), "--mono", "-o", str(wav)])
        dst = OUT / (f"{name}_{i}.ogg" if n > 1 else f"{name}.ogg")
        ff = ["ffmpeg", "-y", "-loglevel", "error", "-i", str(wav), "-ac", "1", "-ar", SR]
        if af:
            ff += ["-af", af]
        run(ff + ["-c:a", "libvorbis", "-q:a", "1" if loop else "3", str(dst)])
        return f"{dst.name}: {dst.stat().st_size // 1024} KB"


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    only = set(sys.argv[1:])
    jobs = [(name, i, spec[2], spec[0], spec[1], len(spec) > 3)
            for name, spec in SOUNDS.items() if not only or name in only
            for i in range(1, spec[2] + 1)]
    with ThreadPoolExecutor(4) as pool:
        for line in pool.map(render, jobs):
            print(line, flush=True)


if __name__ == "__main__":
    main()
