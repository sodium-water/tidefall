use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};
use macroquad::rand::gen_range;

// Sound effects are rendered offline with earshot (tools/sfx/render.py) and baked into the binary.
macro_rules! sfx {
    ($name:literal) => {
        load_sound_from_bytes(include_bytes!(concat!("../assets/sfx/", $name, ".ogg")))
            .await
            .expect($name)
    };
}
macro_rules! takes {
    ($($name:literal),+) => { Takes::new(vec![$(sfx!($name)),+]) };
}

/// A set of takes of one sound; each trigger plays a different take than the last.
struct Takes {
    sounds: Vec<Sound>,
    last: usize,
}

impl Takes {
    fn new(sounds: Vec<Sound>) -> Self {
        Self { sounds, last: 0 }
    }

    fn play(&mut self, volume: f32) {
        let n = self.sounds.len();
        let mut i = gen_range(0, n);
        if n > 1 && i == self.last {
            i = (i + 1) % n;
        }
        self.last = i;
        play_at(&self.sounds[i], volume * gen_range(0.85, 1.0));
    }
}

/// Plays a one-shot at a given volume. The volume goes with the play message, so it neither
/// plays at full volume nor changes the volume of other copies of the sound still ringing.
fn play_at(s: &Sound, volume: f32) {
    play_sound(s, PlaySoundParams { looped: false, volume: volume.clamp(0.0, 1.0) });
}

/// Below this a loop is inaudible, so it is stopped and the mixer skips it.
const BED_SILENT: f32 = 0.002;
/// Smallest volume change worth sending to the audio thread.
const BED_STEP: f32 = 0.004;

/// A looping sound that glides toward a target volume. It is only in the mixer while audible.
struct Bed {
    sound: Sound,
    vol: f32,
    sent: f32,
    playing: bool,
}

impl Bed {
    fn start(sound: Sound) -> Self {
        Self { sound, vol: 0.0, sent: 0.0, playing: false }
    }

    fn glide(&mut self, target: f32, rate: f32, dt: f32) {
        self.vol += (target - self.vol) * (dt * rate).min(1.0);
        let vol = self.vol.clamp(0.0, 1.0);
        if !self.playing {
            if target > BED_SILENT && vol > BED_SILENT {
                play_sound(&self.sound, PlaySoundParams { looped: true, volume: vol });
                self.playing = true;
                self.sent = vol;
            }
        } else if target <= BED_SILENT && vol <= BED_SILENT {
            stop_sound(&self.sound);
            self.playing = false;
            self.vol = 0.0;
        } else if (vol - self.sent).abs() > BED_STEP {
            set_sound_volume(&self.sound, vol);
            self.sent = vol;
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Surface {
    Dirt,
    Rock,
    Board,
    Wood,
    Stairs,
    Puddle,
}

/// Where the player is, for the ambience beds.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Outdoors,
    Indoors,
    Underwater,
}

pub struct StormAudio {
    step_dirt: Takes,
    step_rock: Takes,
    step_board: Takes,
    step_wood: Takes,
    step_stairs: Takes,
    step_puddle: Takes,
    body_fall: Takes,
    ocean_splash: Takes,
    thunder_close: Takes,
    thunder_far: Sound,
    thunder_indoor: Sound,
    heartbeat: Sound,
    abyssal_groan: Takes,
    stalker_growl: Takes,
    stalker_scream: Sound,
    lev_call: Takes,
    lev_roar: Sound,
    far_steps: Takes,
    far_metal: Takes,
    far_door: Sound,
    sonar_ping: Sound,
    light_click: Sound,
    item_switch: Sound,
    menu_click: Sound,
    wade: Bed,
    breath: Bed,
    rain: Bed,
    wind: Bed,
    wind_soft: Bed,
    interior: Bed,
    underwater: Bed,
    motor: Bed,
    hb_timer: f32,
    groan_timer: f32,
    distant_timer: f32,
    pending_thunder: Option<(f32, f32, bool)>,
}

impl StormAudio {
    pub async fn new() -> Self {
        Self {
            step_dirt: takes!("step_dirt_1", "step_dirt_2", "step_dirt_3"),
            step_rock: takes!("step_rock_1", "step_rock_2", "step_rock_3"),
            step_board: takes!("step_board_1", "step_board_2", "step_board_3"),
            step_wood: takes!("step_wood_1", "step_wood_2", "step_wood_3"),
            step_stairs: takes!("step_stairs_1", "step_stairs_2", "step_stairs_3"),
            step_puddle: takes!("step_puddle_1", "step_puddle_2", "step_puddle_3"),
            body_fall: takes!("body_fall_1", "body_fall_2"),
            ocean_splash: takes!("ocean_splash_1", "ocean_splash_2"),
            thunder_close: takes!("thunder_out_1", "thunder_out_2"),
            thunder_far: sfx!("thunder_far"),
            thunder_indoor: sfx!("thunder_in"),
            heartbeat: sfx!("heartbeat"),
            abyssal_groan: takes!("abyssal_groan_1", "abyssal_groan_2"),
            stalker_growl: takes!("stalker_growl_1", "stalker_growl_2"),
            stalker_scream: sfx!("stalker_scream"),
            lev_call: takes!("lev_call_1", "lev_call_2"),
            lev_roar: sfx!("lev_roar"),
            far_steps: takes!("far_steps_1", "far_steps_2"),
            far_metal: takes!("far_metal_1", "far_metal_2"),
            far_door: sfx!("far_door"),
            sonar_ping: sfx!("sonar_ping"),
            light_click: sfx!("light_click"),
            item_switch: sfx!("item_switch"),
            menu_click: sfx!("menu_click"),
            wade: Bed::start(sfx!("wade_loop")),
            breath: Bed::start(sfx!("panic_breath")),
            rain: Bed::start(sfx!("rain_out")),
            wind: Bed::start(sfx!("wind_out")),
            wind_soft: Bed::start(sfx!("wind_soft")),
            interior: Bed::start(sfx!("interior")),
            underwater: Bed::start(sfx!("underwater")),
            motor: Bed::start(sfx!("scooter_motor")),
            hb_timer: 0.4,
            groan_timer: 6.0,
            distant_timer: 25.0,
            pending_thunder: None,
        }
    }

    fn once(s: &Sound, vol: f32) {
        play_at(s, vol);
    }

    // ---- footsteps and body ----

    pub fn trigger_step(&mut self, surface: Surface, speed_ratio: f32) {
        let base = (0.15 + speed_ratio * 0.22).clamp(0.13, 0.37);
        let outside = base * 0.65;
        match surface {
            Surface::Dirt => self.step_dirt.play(outside),
            Surface::Rock => self.step_rock.play(outside),
            Surface::Board => self.step_board.play(outside),
            Surface::Puddle => self.step_puddle.play(outside * 0.95),
            Surface::Wood => self.step_wood.play(base * 1.2),
            Surface::Stairs => self.step_stairs.play(base * 1.25),
        }
    }

    pub fn trigger_body_fall(&mut self, strength: f32) {
        self.body_fall.play((0.4 + strength * 0.5).clamp(0.3, 0.9));
    }

    // ---- water ----

    /// Going into or out of the sea.
    pub fn trigger_ocean_splash(&mut self) {
        self.ocean_splash.play(0.6);
    }

    pub fn trigger_sonar(&mut self) {
        Self::once(&self.sonar_ping, 0.7);
    }

    // ---- gear and UI ----

    pub fn trigger_light_click(&mut self) {
        Self::once(&self.light_click, 0.45);
    }

    pub fn trigger_item_switch(&mut self) {
        Self::once(&self.item_switch, 0.4);
    }

    pub fn trigger_menu_click(&mut self) {
        Self::once(&self.menu_click, 0.5);
    }

    // ---- creatures (closeness 0 = far, 1 = on top of you) ----

    pub fn trigger_stalker_growl(&mut self, closeness: f32) {
        self.stalker_growl.play(0.15 + closeness * 0.6);
    }

    pub fn trigger_stalker_scream(&mut self) {
        Self::once(&self.stalker_scream, 0.9);
    }

    pub fn trigger_leviathan_call(&mut self, closeness: f32) {
        self.lev_call.play(0.25 + closeness * 0.6);
    }

    pub fn trigger_leviathan_roar(&mut self) {
        Self::once(&self.lev_roar, 0.95);
    }

    pub fn schedule_thunder(&mut self, distance_m: f32) {
        let delay = (distance_m / 343.0).clamp(0.08, 3.2);
        let vol = (1.0 - distance_m / 240.0).clamp(0.30, 0.95);
        self.pending_thunder = Some((delay, vol, distance_m < 90.0));
    }

    // ---- per frame ----

    pub fn update_horror(&mut self, dt: f32, panic: f32, depth_m: f32) {
        if panic > 0.12 {
            self.hb_timer -= dt;
            if self.hb_timer <= 0.0 {
                Self::once(&self.heartbeat, (panic * 0.85).clamp(0.10, 0.85));
                self.hb_timer = (0.88 - panic * 0.48).clamp(0.36, 0.90);
            }
        }
        let target = if panic > 0.12 { (panic * 0.5).clamp(0.05, 0.5) } else { 0.0 };
        self.breath.glide(target, 2.0, dt);

        if depth_m > 55.0 {
            self.groan_timer -= dt;
            if self.groan_timer <= 0.0 {
                let d_fac = ((depth_m - 55.0) / 180.0).clamp(0.25, 0.90);
                self.abyssal_groan.play(d_fac * 0.75);
                self.groan_timer = 11.0 + gen_range(0.0, 9.0);
            }
        }
    }

    /// Ambience beds, the scooter motor, distant one-off noises and pending thunder.
    pub fn update(&mut self, dt: f32, wading_intensity: f32, place: Place, motor: f32) {
        self.wade.glide((wading_intensity * 0.30).clamp(0.0, 0.30), 8.0, dt);
        // (rain, gale, soft wind under the storm, lighthouse creaks, underwater)
        let (rain, wind, soft, inside, under) = match place {
            Place::Outdoors => (0.32, 0.22, 0.12, 0.0, 0.0),
            Place::Indoors => (0.0, 0.0, 0.08, 0.40, 0.0),
            Place::Underwater => (0.0, 0.0, 0.0, 0.0, 0.45),
        };
        self.rain.glide(rain, 3.0, dt);
        self.wind.glide(wind, 3.0, dt);
        self.wind_soft.glide(soft, 3.0, dt);
        self.interior.glide(inside, 3.0, dt);
        self.underwater.glide(under, 4.0, dt);
        let motor_target = if place == Place::Underwater { motor * 0.5 } else { 0.0 };
        self.motor.glide(motor_target, 6.0, dt);

        // Long quiet stretches broken by a sound from somewhere you can't see.
        self.distant_timer -= dt;
        if self.distant_timer <= 0.0 {
            self.distant_timer = gen_range(28.0, 70.0);
            let v = gen_range(0.12, 0.28);
            match (place, gen_range(0, 3)) {
                (Place::Indoors, 0 | 1) => self.far_steps.play(v),
                (Place::Indoors, _) => Self::once(&self.far_door, v),
                (Place::Outdoors, 0) => Self::once(&self.far_door, v * 0.8),
                (Place::Outdoors, _) => self.far_metal.play(v),
                (Place::Underwater, _) => self.far_metal.play(v * 0.7),
            }
        }

        if let Some((ref mut timer, vol, close)) = self.pending_thunder {
            *timer -= dt;
            if *timer <= 0.0 {
                self.pending_thunder = None;
                match place {
                    Place::Indoors => Self::once(&self.thunder_indoor, vol * 0.8),
                    Place::Underwater => Self::once(&self.thunder_indoor, vol * 0.4),
                    Place::Outdoors if close => self.thunder_close.play(vol),
                    Place::Outdoors => Self::once(&self.thunder_far, vol),
                }
            }
        }
    }
}
