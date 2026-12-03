# Audio performance: why the SFX remaster made the game laggier

Reported: after commit 348e3cd ("Remaster sound effects with earshot") the game got
noticeably laggier on a low-spec Windows PC. Fixed on branch `sfx-remaster`.

## How macroquad audio works (quad-snd 0.2.8)

- Every sound is fully decoded at load into 44.1 kHz **stereo f32** PCM in RAM.
  Mono or non-44.1k files are converted to stereo and resampled (nearest neighbour) at load.
- One audio thread mixes every playing instance, every sample, **whether its volume is 0 or not**.
  A looped sound started at volume 0 costs exactly as much as an audible one.
- `set_sound_volume` sends a message to the audio thread, which scans all playing
  instances of that sound and sets **all** of their volumes.
- `play_sound_once` always plays at volume 1.0.

## Before (05c3716) vs after (348e3cd)

| | Before | After remaster |
|---|---|---|
| Sounds loaded | 10, generated in code at 44.1 kHz | 52 ogg files, mono 32 kHz |
| Decoded PCM in RAM | a few MB | ~73 MB (converted + resampled at startup) |
| Loops always in the mixer | 1 (wade) | 8 (wade, breath, rain, wind, soft wind, interior, underwater, motor), all running even when silent |
| Volume messages per frame | 1 | 8 |
| Ground check per frame while walking | 1 puddle lookup | `step_surface`: up to ~15 `terrain_height` calls |

## What was wrong

1. **8 always-on loops.** `Bed::start` started every ambience loop at volume 0 and never
   stopped it, so the audio thread mixed 8 long streams (up to 20 s / 7 MB each) all the
   time, even though at most ~4 are audible in any one place. On a weak CPU this competes
   with the game thread and causes frame drops and audio crackle.
2. **8 volume messages every frame**, even when the volume had not changed.
3. **Ground surface lookup every frame** while walking (indoor check, terrain samples,
   puddle depth computed twice).
4. **Bug: one-shots played at full volume.** The code called `set_sound_volume` and then
   `play_sound_once`. The volume message only reaches copies already playing, and the new
   copy starts at 1.0. Every footstep, thunderclap and growl played at max volume (louder,
   clipping), and re-triggering a sound changed the volume of copies still ringing.

## Fixes (src/audio.rs, src/main.rs)

1. `Bed` now only plays while audible: it starts (`play_sound` looped) when its target
   rises above 0.002 and calls `stop_sound` once it has faded below that, so the mixer
   only carries the loops you can hear.
2. `Bed::glide` only sends a volume message when the volume moved by more than 0.004.
3. One-shots use `play_sound` with `PlaySoundParams { volume }` (`play_at`), so they play
   at the intended volume and never touch other copies.
4. `step_surface` returns `(Surface, puddle_depth)` and is cached in `surf_cache`; it is
   recomputed only when a foot lands or the player has moved 0.25 m.

Side effect of fix 3: one-shots are now quieter than in 348e3cd (they play at the volumes
the code always asked for). If anything feels too quiet, raise the numbers in `audio.rs`.

## Rules for future sound work

- Never leave a looped sound playing at volume 0; stop it and restart it.
- Pass the volume in `PlaySoundParams`; do not use `set_sound_volume` + `play_sound_once`.
- Only send volume changes when they change.
- RAM per sound = seconds x 44100 x 2 x 4 bytes (~350 KB per second), whatever the ogg size.
  Keep loops short and render assets at 44.1 kHz (tools/sfx/render.py) to avoid the
  low-quality nearest-neighbour resample at load.

## Not changed (possible next steps)

- Assets are still 32 kHz mono; re-rendering at 44.1 kHz would improve quality and load time.
- All sounds still decode at startup (~73 MB). Shortening the 20 s beds (rain, wind,
  underwater) to ~8 s loops would cut ~25 MB.
