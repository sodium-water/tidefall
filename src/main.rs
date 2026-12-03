#[allow(dead_code)]
mod character;
mod atmosphere;
mod viewmodel;
mod world;
mod ocean;
mod submarine;
mod ragdoll;
mod entities;
mod audio;

use atmosphere::HorrorAtmosphere;
use character::{GearMode, Gender};
use macroquad::prelude::*;
use viewmodel::{FirstPersonViewmodel, HeldItem};
use world::{RigWorld, terrain_height};
use ocean::{OceanWorld, wave_height};
use audio::{Place, StormAudio, Surface};
use std::sync::atomic::{AtomicBool, Ordering};

static UI_CLICKED: AtomicBool = AtomicBool::new(false);

#[derive(PartialEq)]
enum MenuPage { None, Main, Settings, Controls }

fn draw_flashlight_housing(origin: Vec3, dir: Vec3) {
    let fwd = dir.normalize_or_zero();
    let up_ref = if fwd.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
    let right = fwd.cross(up_ref).normalize();
    let up = right.cross(fwd).normalize();

    let mut verts: Vec<Vertex> = Vec::new();
    let mut indices: Vec<u16> = Vec::new();
    let stations = [
        (-0.14, 0.022, Color::from_rgba(32, 38, 46, 255)),
        (-0.02, 0.022, Color::from_rgba(32, 38, 46, 255)),
        (-0.01, 0.025, Color::from_rgba(232, 184, 38, 255)),
        ( 0.05, 0.025, Color::from_rgba(232, 184, 38, 255)),
        ( 0.06, 0.036, Color::from_rgba(195, 165, 72, 255)),
        ( 0.11, 0.038, Color::from_rgba(195, 165, 72, 255)),
        ( 0.112, 0.030, Color::from_rgba(220, 248, 255, 255)),
        ( 0.114, 0.001, Color::from_rgba(220, 248, 255, 255)),
    ];

    let segs = 16usize;
    for &(z_off, rad, col) in &stations {
        let center = origin + fwd * z_off;
        for s in 0..segs {
            let ang = (s as f32 / segs as f32) * std::f32::consts::TAU;
            let radial = right * ang.cos() + up * ang.sin();
            verts.push(Vertex {
                position: center + radial * rad,
                uv: Vec2::ZERO,
                color: col.into(),
                normal: vec4(radial.x, radial.y, radial.z, 0.0),
            });
        }
    }
    let s16 = segs as u16;
    for r in 0..(stations.len() as u16 - 1) {
        for s in 0..s16 {
            let sn = (s + 1) % s16;
            let (i00, i10) = (r * s16 + s, r * s16 + sn);
            let (i01, i11) = ((r + 1) * s16 + s, (r + 1) * s16 + sn);
            indices.extend_from_slice(&[i00, i10, i11, i00, i11, i01]);
        }
    }
    draw_mesh(&Mesh { vertices: verts, indices, texture: None });
}
fn window_conf() -> Conf { Conf { window_title: "TIDEFALL: Null Reach".to_owned(), window_width: 1280, window_height: 720, fullscreen: false, window_resizable: true, ..Default::default() } }
#[macroquad::main(window_conf)]
async fn main() {
    let mut gender = Gender::Male;
    let mut gear = GearMode::SurfaceWetsuit;
    let mut vm = FirstPersonViewmodel::new(gender, gear);
    let rig = RigWorld::new();
    let mut ocean = OceanWorld::new();
    let mut atmo = HorrorAtmosphere::new();
    let mut audio = StormAudio::new().await;

    let scooter_mesh = submarine::SeaScooterMesh::new();
    let mut pos = vec3(12.0, 3.2, 42.0);
    let mut is_fullscreen = false;
    let mut scooter = submarine::SeaScooterState::new();
    let mut upgrades = submarine::ScooterUpgrades::new();
    let mut upg_cat: usize = 0;
    let mut hotbar_slot: usize = 0;
    let mut frame_idx: u32 = 0;
    let mut stamina: f32 = 100.0;
    let mut exhausted: bool = false;
    let mut health: f32 = 100.0;
    let mut oxygen: f32 = 100.0;
    let mut sanity: f32 = 100.0;
    let mut flashbang_alpha: f32 = 0.0;
    let mut prev_light_on: bool = false;
    let mut sonar_ping_timer: f32 = 0.0;
    let mut sonar_readout: String = String::new();
    let mut lightning_strike_cd: f32 = 12.0;
    let mut noise_level: f32 = 0.0;
    let mut blackout_alpha: f32 = 0.0;
    let mut air_peak_y: f32 = 3.2;
    let mut player_ragdoll = ragdoll::DiverRagdoll::inactive();
    let mut dummy_ragdoll = ragdoll::DiverRagdoll::inactive();
    let mut stalker = entities::PuddleStalker::new();
    let mut leviathan = entities::AbyssalLeviathan::new();
    let mut rare_ores: u32 = 0;
    let mut ores_collected: u32 = 0;
    const ORES_REQUIRED: u32 = 5;
    let mut status_toast = String::new();
    let mut toast_timer = 0.0_f32;
    let mut near_chest;
    let mut near_sub_bay;
    let refl_rt = render_target(480, 270);
    refl_rt.texture.set_filter(FilterMode::Linear);
    let mut vel = Vec3::ZERO;
    let mut cam_yaw: f32 = std::f32::consts::PI;
    let mut cam_pitch: f32 = 0.0;
    let mut is_crouching = false;
    let mut is_swimming = false;
    let mut shoulder_light_on = false;
    let mut test_beacon: Option<(Vec3, Vec3)> = None;

    let mut bob_phase: f32 = 0.0;
    let mut eye_height: f32 = 1.66;
    let mut land_dip: f32 = 0.0;
    let mut was_grounded = true;
    let mut was_head_under = false;
    let mut prev_lightning: f32 = 0.0;
    let mut last_step_idx: i64 = 0;
    let mut last_step_y: f32 = 0.0;
    let mut surf_cache: (Vec3, Surface, f32) = (Vec3::splat(1.0e6), Surface::Dirt, 0.0);
    let mut prev_stalker_mode = std::mem::discriminant(&entities::StalkerMode::Lurking);
    let mut prev_lev_mode = std::mem::discriminant(&entities::LeviathanMode::Patrol);
    let mut growl_cd: f32 = 0.0;
    let mut wet_visor_timer: f32 = 0.0;
    let mut is_grounded = true;

    let mut menu = MenuPage::None;
    let locker_pos = vec3(-26.8, 15.4, -36.3);
    
    
    let mut near_locker;
    let mut mouse_sens: f32 = 2.4;
    let mut invert_y = false;

    set_cursor_grab(true);
    show_mouse(false);

    loop {
        let dt = get_frame_time().min(0.05);
        frame_idx = frame_idx.wrapping_add(1);
        if is_key_pressed(KeyCode::F11) {
            is_fullscreen = !is_fullscreen;
            set_fullscreen(is_fullscreen);
        }
        let time = get_time() as f32;

        if is_key_pressed(KeyCode::Escape) {
            menu = if menu == MenuPage::None { MenuPage::Main } else { MenuPage::None };
            let paused = menu != MenuPage::None;
            set_cursor_grab(!paused);
            show_mouse(paused);
        }

        let mut mouse_delta = Vec2::ZERO;
        if menu == MenuPage::None {
            if is_key_pressed(KeyCode::F1) {
                scooter.owned = true;
                scooter.in_world = false;
                hotbar_slot = 1;
                status_toast = "[DEV] Sea Scooter equipped in Slot 2!".to_string();
                toast_timer = 2.8;
            }
            if is_key_pressed(KeyCode::F2) {
                ores_collected += 5;
                status_toast = format!("[DEV] +5 Common Ores (Total: {})", ores_collected);
                toast_timer = 2.5;
            }
            if is_key_pressed(KeyCode::F3) {
                rare_ores += 5;
                status_toast = format!("[DEV] +5 Abyssal Ores (Total: {})", rare_ores);
                toast_timer = 2.5;
            }
            if is_key_pressed(KeyCode::H) {
                let spawn_p = pos + vec3(cam_yaw.sin(), 0.0, cam_yaw.cos()) * 2.4;
                dummy_ragdoll = ragdoll::DiverRagdoll::spawn_standing(spawn_p, cam_yaw + 3.14, Vec3::ZERO, false);
                status_toast = "[TEST] Spawned Diver Humanoid (Press J to drop from height)".to_string();
                toast_timer = 3.0;
            }
            if is_key_pressed(KeyCode::J) {
                let drop_p = pos + vec3(cam_yaw.sin(), 0.0, cam_yaw.cos()) * 2.8 + Vec3::Y * 13.5;
                dummy_ragdoll = ragdoll::DiverRagdoll::spawn_standing(drop_p, cam_yaw + 3.14, Vec3::ZERO, false);
                status_toast = "[TEST] Dropped Diver Humanoid from 13.5m!".to_string();
                toast_timer = 2.8;
            }
            if is_key_pressed(KeyCode::K) {
                let sp = pos + vec3(cam_yaw.sin(), 0.0, cam_yaw.cos()) * 3.4;
                stalker.active = true;
                stalker.pos = vec3(sp.x, ragdoll::DiverRagdoll::floor_at(sp), sp.z);
                stalker.yaw = cam_yaw + std::f32::consts::PI;
                stalker.emergence = if stalker.emergence < 0.5 { 1.0 } else { 0.0 };
                status_toast = if stalker.emergence > 0.5 {
                    "[MODEL] Puddle Stalker: RISEN POSE (Press K to flatten into puddle)".to_string()
                } else {
                    "[MODEL] Puddle Stalker: PUDDLE LURK POSE (Press K to rise)".to_string()
                };
                toast_timer = 3.0;
            }
            if is_key_pressed(KeyCode::L) {
                leviathan.active = true;
                let aim = vec3(cam_yaw.sin() * cam_pitch.cos(), cam_pitch.sin(), cam_yaw.cos() * cam_pitch.cos());
                leviathan.pos = pos + Vec3::Y * eye_height + aim * 18.0;
                leviathan.yaw = cam_yaw + std::f32::consts::PI;
                leviathan.pitch = 0.0;
                leviathan.mode = entities::LeviathanMode::Investigate;
                leviathan.aggro = 0.55;
                leviathan.last_heard_pos = pos;
                status_toast = "[TEST] Leviathan summoned ahead — cut lights & noise to survive!".to_string();
                toast_timer = 3.2;
            }
            let prev_slot = hotbar_slot;
            if is_key_pressed(KeyCode::Key1) { hotbar_slot = 0; }
            if is_key_pressed(KeyCode::Key2) { hotbar_slot = 1; }
            if is_key_pressed(KeyCode::Key3) { hotbar_slot = 2; }
            if is_key_pressed(KeyCode::Key4) { hotbar_slot = 3; }
            if hotbar_slot != prev_slot { audio.trigger_item_switch(); }
            vm.set_item(HeldItem::EmptyHands);

            let holding_scooter = hotbar_slot == 1 && scooter.owned && !scooter.in_world;
            if holding_scooter && shoulder_light_on {
                shoulder_light_on = false;
            }
            if is_key_pressed(KeyCode::F) {
                audio.trigger_light_click();
                if holding_scooter {
                    scooter.light_on = !scooter.light_on;
                    shoulder_light_on = false;
                } else {
                    scooter.light_on = false;
                    shoulder_light_on = !shoulder_light_on;
                }
            }
            // Automatic submersion when crossing wave_height (no manual [V] needed!)

            if is_key_pressed(KeyCode::G) {
                gender = if gender == Gender::Male { Gender::Female } else { Gender::Male };
                vm.set_appearance(gender, gear);
            }
            if is_key_pressed(KeyCode::B) {
                gear = if gear == GearMode::SurfaceWetsuit { GearMode::DivingGear } else { GearMode::SurfaceWetsuit };
                vm.set_appearance(gender, gear);
            }

            mouse_delta = mouse_delta_position();
            cam_yaw += mouse_delta.x * mouse_sens;
            let y_sign = if invert_y { -1.0 } else { 1.0 };
            cam_pitch = (cam_pitch + mouse_delta.y * mouse_sens * 0.85 * y_sign).clamp(-1.535, 1.535);

            let mut input = Vec2::ZERO;
            if is_key_down(KeyCode::W) { input.y += 1.0; }
            if is_key_down(KeyCode::S) { input.y -= 1.0; }
            if is_key_down(KeyCode::A) { input.x -= 1.0; }
            if is_key_down(KeyCode::D) { input.x += 1.0; }

            let fwd_aim = vec3(
                cam_yaw.sin() * cam_pitch.cos(),
                cam_pitch.sin(),
                cam_yaw.cos() * cam_pitch.cos(),
            ).normalize();
            let right_aim = vec3(-cam_yaw.cos(), 0.0, cam_yaw.sin());

            let holding_dpv = hotbar_slot == 1 && scooter.owned && !scooter.in_world;
            if holding_dpv && is_key_pressed(KeyCode::G) {
                scooter.in_world = true;
                scooter.light_on = false;
                scooter.pos = pos + vec3(0.0, 1.1, 0.0) + fwd_aim * 0.9;
                scooter.vel = fwd_aim * 2.5 + Vec3::Y * 1.2;
                scooter.yaw = cam_yaw;
                hotbar_slot = 0;
                status_toast = "Dropped Sea Scooter".to_string();
                toast_timer = 2.2;
            }

            let want_fast = is_key_down(KeyCode::LeftShift) && input.length_squared() > 0.01;
            if want_fast && !exhausted && stamina > 0.0 {
                stamina = (stamina - 28.0 * dt).max(0.0);
                if stamina <= 0.01 { exhausted = true; }
            } else {
                stamina = (stamina + 18.0 * dt).min(100.0);
                if exhausted && stamina >= 25.0 { exhausted = false; }
            }
            let can_boost = want_fast && !exhausted;

            if is_swimming {
                let dpv_active = holding_dpv && input.length_squared() > 0.01;
                scooter.prop_angle += (if dpv_active { 26.0 } else { 1.5 }) * dt;
                let swim_max = if dpv_active {
                    3.2 * upgrades.speed_mult() * if can_boost { 1.32 } else { 1.0 }
                } else if can_boost {
                    4.8
                } else {
                    3.2
                };
                let vert_in = (if is_key_down(KeyCode::Space) { 1.0 } else { 0.0 })
                    - (if is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::C) {
                        1.0
                    } else {
                        0.0
                    });
                let wish_3d = (fwd_aim * input.y + right_aim * input.x + Vec3::Y * vert_in)
                    .normalize_or_zero();
                let drag_rate = if wish_3d.length_squared() > 0.01 { 4.2 } else { 2.1 };
                vel = vel.lerp(wish_3d * swim_max, (dt * drag_rate).min(1.0));
                let drift = vec3((time * 0.7).sin() * 0.04, (time * 1.1).cos() * 0.05, 0.0);
                pos += (vel + drift) * dt;
                rig.resolve_swim(&mut pos, 0.42);
                is_grounded = false;
                was_grounded = false;
                land_dip = 0.0;
                air_peak_y = pos.y;
            } else if player_ragdoll.is_ragdoll {
                player_ragdoll.update(dt);
                pos = player_ragdoll.nodes[2].pos;
                vel = Vec3::ZERO;
                is_grounded = false;
            } else {
                if !is_grounded {
                    if pos.y > air_peak_y { air_peak_y = pos.y; }
                } else {
                    if !was_grounded {
                        land_dip = 0.14;
                        let fall_h = (air_peak_y - pos.y).max(0.0);
                        if fall_h > 0.4 && fall_h <= 4.0 {
                            // Landing from a jump: both feet hit, so a firm step on whatever is underfoot.
                            let (surf, _) = step_surface(&rig, pos, pos.y - last_step_y);
                            audio.trigger_step(surf, 0.6 + fall_h * 0.15);
                        }
                        if fall_h > 4.0 {
                            let fall_dmg = (fall_h - 4.0) * 15.5;
                            health = (health - fall_dmg).max(0.0);
                            audio.trigger_body_fall(((fall_h - 4.0) / 8.0).clamp(0.0, 1.0));
                            status_toast = format!("Fall Damage: -{:.0} HP ({:.1}m drop)", fall_dmg, fall_h);
                            toast_timer = 2.6;
                            if fall_dmg >= 34.0 || health <= 0.01 {
                                player_ragdoll = ragdoll::DiverRagdoll::spawn_standing(pos, cam_yaw, vel, true);
                                player_ragdoll.trigger_ragdoll(vel + Vec3::Y * 1.5);
                            }
                        }
                    }
                    air_peak_y = pos.y;
                }
                was_grounded = is_grounded;
                land_dip = land_dip.lerp(0.0, (dt * 11.0).min(1.0));

                if is_key_pressed(KeyCode::C) || is_key_pressed(KeyCode::LeftControl) {
                    is_crouching = !is_crouching;
                }
                let sprinting = can_boost && !is_crouching;
                if sprinting { is_crouching = false; }

                if is_key_pressed(KeyCode::Space) && is_grounded {
                    is_crouching = false;
                    vel.y = 4.8;
                    is_grounded = false;
                }

                let max_spd = if is_crouching { 1.75 } else if sprinting { 6.6 } else { 3.3 };
                let fwd_xz = vec3(cam_yaw.sin(), 0.0, cam_yaw.cos());
                let wish_xz = (fwd_xz * input.y + right_aim * input.x).normalize_or_zero();
                let accel = if is_grounded { 13.0 } else { 4.5 };
                let horiz = vec3(vel.x, 0.0, vel.z).lerp(wish_xz * max_spd, (dt * accel).min(1.0));
                vel.x = horiz.x;
                vel.z = horiz.z;
                vel.y -= 18.0 * dt;
                pos += vel * dt;
                let col_h = if is_crouching { 1.15 } else { 1.75 };
                is_grounded = rig.resolve_walk(&mut pos, &mut vel, 0.36, col_h);
            }
        }

        let min_ground_y = terrain_height(pos.x, pos.z);
        if pos.y < min_ground_y {
            pos.y = min_ground_y;
            if vel.y < 0.0 { vel.y = 0.0; }
            if !is_swimming { is_grounded = true; }
        }

        let speed = if is_swimming { vel.length() } else { vec2(vel.x, vel.z).length() };
        let target_eye = if is_swimming { 1.35 } else if is_crouching { 1.08 } else { 1.66 };
        eye_height = eye_height.lerp(target_eye, (dt * 10.0).min(1.0));

        let bob_rate = if is_swimming { 2.4 + speed * 0.55 } else if speed > 0.2 { speed * 2.35 } else { 1.6 };
        bob_phase += bob_rate * dt;
        let move_blend = (speed / 6.5).clamp(0.0, 1.0);

        let (bob_x, bob_y, roll_tilt) = if is_swimming {
            (bob_phase.cos() * 0.032, (time * 1.9).sin() * 0.042, bob_phase.sin() * 0.022)
        } else if speed > 0.2 && is_grounded {
            let amp = 0.022 + move_blend * 0.032;
            (bob_phase.cos() * amp * 0.75, (bob_phase * 2.0).sin() * amp, bob_phase.cos() * 0.014 * move_blend)
        } else {
            (0.0, (time * 2.0).sin() * 0.008, 0.0)
        };

        let fwd_3d = vec3(
            cam_yaw.sin() * cam_pitch.cos(),
            cam_pitch.sin(),
            cam_yaw.cos() * cam_pitch.cos(),
        ).normalize();
        let right_3d = vec3(-cam_yaw.cos(), 0.0, cam_yaw.sin());
        let cam_pos = if player_ragdoll.is_ragdoll {
            player_ragdoll.nodes[0].pos + Vec3::Y * 0.12
        } else {
            pos + vec3(0.0, eye_height + bob_y - land_dip, 0.0) + right_3d * bob_x
        };

        // Strict swimming condition: submerged in ocean (cam_pos.y < water_y) => true; above water => false!
        let water_y = wave_height(cam_pos.x, cam_pos.z, time);
        let was_swimming = is_swimming;
        is_swimming = cam_pos.y < water_y;
        if is_swimming != was_swimming {
            audio.trigger_ocean_splash();
            if !is_swimming { wet_visor_timer = 3.5; }
        }
        let head_under = is_swimming;
        if head_under != was_head_under {
            was_head_under = head_under;
        }

        if flashbang_alpha > 0.0 {
            flashbang_alpha = (flashbang_alpha - dt * 0.42).max(0.0);
        }
        if lightning_strike_cd > 0.0 {
            lightning_strike_cd = (lightning_strike_cd - dt).max(0.0);
        }
        if atmo.lightning_intensity > 0.72 && prev_lightning <= 0.72 {
            let strike_dist = (vec2(pos.x, pos.z).length() + 45.0).max(25.0);
            audio.schedule_thunder(strike_dist);
            // Chance for direct lightning strike when outdoors in the storm -> full white flashbang!
            let outdoors_exposed = !is_swimming && !rig.is_indoors(cam_pos) && pos.y > 1.5;
            let rng = ((time * 91.7).sin() * 43758.5453).fract().abs();
            if outdoors_exposed && lightning_strike_cd <= 0.0 && rng < 0.44 {
                lightning_strike_cd = 16.0;
                flashbang_alpha = 1.0;
                cam_pitch = (cam_pitch + 0.32).min(1.4);
                health = (health - 22.0).max(1.0);
                sanity = (sanity - 18.0).max(0.0);
                audio.schedule_thunder(1.0);
                status_toast = "STRUCK BY LIGHTNING! Vision blinded!".to_string();
                toast_timer = 3.5;
            }
        }
        prev_lightning = atmo.lightning_intensity;

        let cam_indoors = rig.is_indoors(cam_pos);
        let mut wading_intensity = 0.0;
        // The head bob dips once per stride (bob_y = sin(2 * bob_phase)), so a foot lands every
        // half turn of bob_phase, at its lowest point. Play the step exactly there.
        let step_idx = ((bob_phase - std::f32::consts::FRAC_PI_4 * 3.0) / std::f32::consts::PI).floor() as i64;
        if !is_swimming && is_grounded && speed > 0.35 {
            // The ground lookup costs ~15 terrain samples, so only redo it after moving a bit
            // or when a foot lands (stairs depend on the climb since the last step).
            let stepping = step_idx != last_step_idx;
            if stepping || pos.distance_squared(surf_cache.0) > 0.25 * 0.25 {
                let (surf, depth) = step_surface(&rig, pos, pos.y - last_step_y);
                surf_cache = (pos, surf, depth);
            }
            let (_, surf, p_depth) = surf_cache;
            if surf == Surface::Puddle {
                wading_intensity = (speed / 5.5).clamp(0.15, 1.0) * (p_depth / 0.05).clamp(0.35, 1.0);
            }
            if stepping {
                audio.trigger_step(surf, (speed / 4.5).clamp(0.2, 1.2));
                last_step_y = pos.y;
            }
        } else {
            last_step_y = pos.y;
        }
        last_step_idx = step_idx;
        let place = if head_under { Place::Underwater } else if cam_indoors { Place::Indoors } else { Place::Outdoors };
        let motor_on = hotbar_slot == 1 && scooter.owned && !scooter.in_world && is_swimming && speed > 0.4;
        audio.update(dt, wading_intensity, place, if motor_on { (speed / 4.2).clamp(0.4, 1.0) } else { 0.0 });

        if menu == MenuPage::None {
            vm.update(mouse_delta, speed, is_swimming, dt);
        }
        atmo.update(dt, is_swimming);
        ocean.update(dt, pos, speed);

        if wet_visor_timer > 0.0 { wet_visor_timer = (wet_visor_timer - dt).max(0.0); }
        let under_sway = if head_under { (time * 2.3).sin() * 0.028 } else { 0.0 };
        let up_3d = right_3d.cross(fwd_3d).normalize() + right_3d * (roll_tilt + under_sway);
        let shoulder_pos = cam_pos + right_3d * 0.22 - Vec3::Y * 0.14;
        if toast_timer > 0.0 { toast_timer = (toast_timer - dt).max(0.0); }
        let chest_positions = [
            vec3(-22.0 + 6.3, 8.1, -34.0 + 3.8),
            vec3(-22.0 + 4.3, 8.1, -34.0 + 5.6),
            vec3(-22.0 + 2.4, 8.1, -34.0 - 5.8),
            vec3(-22.0 + 5.2, 8.1, -34.0 - 3.6),
        ];
        let sc_wy = wave_height(scooter.pos.x, scooter.pos.z, time);
        let sc_fy = terrain_height(scooter.pos.x, scooter.pos.z);
        scooter.update_world(dt, time, sc_wy, sc_fy);

        let depth_m = (-cam_pos.y).max(0.0);
        let base_lim = (-upgrades.max_depth()).max(if gear == GearMode::DivingGear { 85.0 } else { 30.0 });
        let crush_lim = base_lim;
        let over_crush = cam_pos.y < -crush_lim;
        if is_swimming {
            let o2_rate = if gear == GearMode::DivingGear { 1.4 } else { 4.5 };
            oxygen = (oxygen - o2_rate * dt).max(0.0);
            if oxygen <= 0.0 { health = (health - 9.0 * dt).max(0.0); }
        } else {
            oxygen = (oxygen + 18.0 * dt).min(100.0);
            if health < 100.0 && !over_crush { health = (health + 3.5 * dt).min(100.0); }
        }
        if over_crush {
            health = (health - (3.5 + (depth_m - crush_lim) * 0.25) * dt).max(0.0);
        }

        let holding_dpv = hotbar_slot == 1 && scooter.owned && !scooter.in_world;
        let active_flood = (holding_dpv && scooter.light_on) || shoulder_light_on;
        let thrust_noise = if holding_dpv && speed > 0.4 { 34.0 * upgrades.noise_mult() } else { 0.0 };
        let target_noise = (speed * 9.5 + thrust_noise + if active_flood { 14.0 } else { 0.0 })
            .clamp(0.0, 100.0);
        noise_level = noise_level.lerp(target_noise, (dt * 5.0).min(1.0));

        let low_vital = (oxygen.min(health) / 22.0).clamp(0.0, 1.0);
        let target_blackout = if health <= 0.01 { 1.0 } else { (1.0 - low_vital) * 0.85 };
        blackout_alpha = blackout_alpha.lerp(target_blackout, (dt * 2.5).min(1.0));
        dummy_ragdoll.update(dt);
        if player_ragdoll.is_ragdoll && health > 0.01 && blackout_alpha < 0.25 && dummy_ragdoll.hp >= 0.0 {
            // Recover from non-lethal fall ragdoll after 2.4s once settled
            if (time * 10.0) as u32 % 180 == 0 && (player_ragdoll.nodes[0].pos - player_ragdoll.nodes[0].old_pos).length() < 0.004 {
                pos = player_ragdoll.nodes[2].pos + Vec3::Y * 0.2;
                player_ragdoll.is_ragdoll = false;
                player_ragdoll.active = false;
            }
        }
        if health <= 0.01 && blackout_alpha > 0.94 {
            pos = vec3(-22.0, 7.6, -30.5);
            vel = Vec3::ZERO;
            health = 100.0;
            oxygen = 100.0;
            sanity = 100.0;
            stalker.mode = entities::StalkerMode::Lurking;
            stalker.aggression = 0.0;
            stamina = 100.0;
            exhausted = false;
            player_ragdoll = ragdoll::DiverRagdoll::inactive();
            status_toast = "Rescued & revived at Lighthouse Ground Floor".to_string();
            toast_timer = 4.0;
        }

        let sub_bay_pos = vec3(-22.0 - 4.8, 8.6, -34.0 - 2.6);
        let upg_bench_pos = vec3(-22.0 - 4.3, 8.6, -34.0 + 3.2);
        let is_looking = |target: Vec3, max_d: f32| -> bool {
            let d = cam_pos.distance(target);
            d <= max_d && (target - cam_pos).normalize_or_zero().dot(fwd_3d) > 0.45
        };

        let mut near_ore_idx: Option<usize> = None;
        let mut best_ore_dist = f32::MAX;
        for (oi, ore) in ocean.ores.iter().enumerate() {
            if ore.collected { continue; }
            let to_ore = ore.pos - cam_pos;
            let dist = to_ore.length();
            let align = to_ore.normalize_or_zero().dot(fwd_3d);
            if ((dist <= 5.0 && align > 0.25) || dist <= 3.2) && dist < best_ore_dist {
                best_ore_dist = dist;
                near_ore_idx = Some(oi);
            }
        }

        let near_world_dpv = scooter.in_world && cam_pos.distance(scooter.pos) <= 3.6;
        near_locker = is_looking(locker_pos, 3.6);
        near_chest = !near_locker && chest_positions.iter().any(|&cp| is_looking(cp, 3.6));
        near_sub_bay = !near_locker && !near_chest && is_looking(sub_bay_pos, 4.2);
        let near_upg = !near_locker && !near_chest && !near_sub_bay && is_looking(upg_bench_pos, 3.2);
        if menu == MenuPage::None && near_upg && is_key_pressed(KeyCode::R) {
            upg_cat = (upg_cat + 1) % 4;
        }
        let (cat_name, cur_mk) = match upg_cat {
            0 => ("Speed", upgrades.speed_tier),
            1 => ("Floodlight", upgrades.light_tier),
            2 => ("Muffler", upgrades.muffler_tier),
            _ => ("Suit Pressure", upgrades.suit_tier),
        };

        let active_interact_prompt: Option<String> = if near_upg {
            if cur_mk >= 3 {
                Some(format!("{} Maxed (Mk.III) ([R] Switch)", cat_name))
            } else if cur_mk == 1 {
                Some(format!("Press E to upgrade {} Mk.II (2 Ores) ([R] Switch)", cat_name))
            } else {
                Some(format!("Press E to upgrade {} Mk.III (2 Abyssal) ([R] Switch)", cat_name))
            }
        } else if near_world_dpv {
            Some("Press E to pick up Sea Scooter".to_string())
        } else if let Some(oi) = near_ore_idx {
            if ocean.ores[oi].is_rare {
                Some("Press E to harvest abyssal pressure ore".to_string())
            } else {
                Some("Press E to harvest ocean ore".to_string())
            }
        } else if near_sub_bay {
            if scooter.owned {
                Some("Sea Scooter fabricated (Slot)".to_string())
            } else if ores_collected >= ORES_REQUIRED {
                Some(format!("Press E to fabricate Sea Scooter ({}/{})", ores_collected, ORES_REQUIRED))
            } else {
                Some("Fabricator: Need 5 Ocean Ores for Sea Scooter".to_string())
            }
        } else if near_chest {
            Some("Press E to search storage chest".to_string())
        } else if near_locker {
            if gear == GearMode::SurfaceWetsuit {
                Some("Press E to equip diving gear".to_string())
            } else {
                Some("Press E to switch to surface wetsuit".to_string())
            }
        } else {
            None
        };

        if menu == MenuPage::None && is_key_pressed(KeyCode::E) {
            if near_world_dpv {
                scooter.in_world = false;
                scooter.owned = true;
                hotbar_slot = 1;
                status_toast = "Picked up Sea Scooter (Slot)".to_string();
                toast_timer = 2.6;
            } else if let Some(oi) = near_ore_idx {
                ocean.ores[oi].collected = true;
                if ocean.ores[oi].is_rare {
                    rare_ores += 1;
                    status_toast = format!("Harvested Abyssal Ore (Total: {})", rare_ores);
                } else {
                    ores_collected += 1;
                    status_toast = format!("Harvested Ocean Ore ({}/{})", ores_collected, ORES_REQUIRED);
                }
                toast_timer = 3.0;
            } else if near_sub_bay && !scooter.owned {
                if ores_collected >= ORES_REQUIRED {
                    ores_collected -= ORES_REQUIRED;
                    scooter.owned = true;
                    scooter.in_world = false;
                    hotbar_slot = 1;
                    status_toast = "Fabricated Sea Scooter! Equipped in Slot".to_string();
                    toast_timer = 3.8;
                } else {
                    status_toast = format!("Need 5 Ocean Ores ({}/{})", ores_collected, ORES_REQUIRED);
                    toast_timer = 3.2;
                }
            } else if near_upg && cur_mk < 3 {
                let can_buy = if cur_mk == 1 { ores_collected >= 2 } else { rare_ores >= 2 };
                if can_buy {
                    if cur_mk == 1 { ores_collected -= 2; } else { rare_ores -= 2; }
                    match upg_cat {
                        0 => upgrades.speed_tier += 1,
                        1 => upgrades.light_tier += 1,
                        2 => upgrades.muffler_tier += 1,
                        _ => upgrades.suit_tier += 1,
                    }
                    let n_mk = if cur_mk == 1 { "Mk.II" } else { "Mk.III" };
                    status_toast = format!("Upgraded {} to {}!", cat_name, n_mk);
                    toast_timer = 3.2;
                } else {
                    let req = if cur_mk == 1 { "2 Common Ores" } else { "2 Abyssal Ores" };
                    status_toast = format!("Need {} to upgrade {}", req, cat_name);
                    toast_timer = 3.0;
                }
            } else if near_chest {
                status_toast = "Storage Chest: Spare O2 Canisters & Salvage Seals".to_string();
                toast_timer = 3.2;
            } else if near_locker {
                gear = if gear == GearMode::SurfaceWetsuit {
                    GearMode::DivingGear
                } else {
                    GearMode::SurfaceWetsuit
                };
                vm.set_appearance(gender, gear);
                status_toast = if gear == GearMode::DivingGear {
                    "Equipped Diving Gear (-85m Limit)".to_string()
                } else {
                    "Switched to Surface Wetsuit (-25m Limit)".to_string()
                };
                toast_timer = 2.8;
            }
        }

        if menu == MenuPage::None {
            if is_key_pressed(KeyCode::T) {
                test_beacon = Some((shoulder_pos, fwd_3d));
            }
            if is_key_pressed(KeyCode::U) {
                test_beacon = None;
            }
        }

        // Skip offscreen 960x540 planar reflection pass when indoors for smooth 120+ FPS on stairs!
        if !is_swimming && !cam_indoors && (frame_idx % 2 == 0) {
            let refl_y = if pos.y < 3.6 && pos.z > 23.0 && (pos.x - 12.0).abs() < 2.3 { 3.2 } else { terrain_height(pos.x, pos.z).max(1.2) };
            let r_cam = vec3(cam_pos.x, 2.0 * refl_y - cam_pos.y, cam_pos.z);
            let r_fwd = vec3(fwd_3d.x, -fwd_3d.y, fwd_3d.z).normalize();
            set_camera(&Camera3D {
                position: r_cam,
                target: r_cam + r_fwd,
                up: Vec3::Y,
                fovy: 72.0_f32.to_radians(),
                render_target: Some(refl_rt.clone()),
                ..Default::default()
            });
            clear_background(atmo.sky_color(false));
            atmo.begin_world_pass(r_cam, shoulder_pos, fwd_3d, false, shoulder_light_on, 1.0, test_beacon, false, None);
            atmo.set_textured(true);
            rig.draw();
            atmo.set_textured(false);
            scooter_mesh.draw_world_scooter(&scooter);
        dummy_ragdoll.draw();
        stalker.stride_phase = time * 4.5;
        stalker.draw(time);

        leviathan.draw(time);
        if player_ragdoll.is_ragdoll { player_ragdoll.draw(); }
            atmo.end_world_pass();
            rig.draw_lantern_glass_and_fresnel(time);
        stalker.draw_glowing_eyes(time);
        leviathan.draw_glow(time);

            atmo.draw_storm_sky_and_puddles(r_cam, pos, 0.0, false);
            // Simplified diver silhouette proxy at player_pos for puddle self-reflection
                        draw_cube(pos + vec3(0.0, 0.85, 0.0), vec3(0.40, 1.25, 0.24), None, Color::new(0.02, 0.03, 0.05, 1.0));
            draw_sphere(pos + vec3(0.0, 1.62, 0.0), 0.15, None, Color::new(0.02, 0.03, 0.05, 1.0));
        }

        set_default_camera();
        clear_background(atmo.sky_color(is_swimming));

        set_camera(&Camera3D {
            position: cam_pos,
            target: cam_pos + fwd_3d,
            up: up_3d.normalize(),
            fovy: (if head_under { 66.0 + (time * 1.9).sin() * 1.8 } else { 72.0 }).to_radians(),
            z_far: 3600.0,
            ..Default::default()
        });

        let depth_now = (-cam_pos.y).max(0.0);
        let in_lit_tower = rig.is_indoors(cam_pos);
        let has_light_on = (hotbar_slot == 1 && scooter.owned && !scooter.in_world && scooter.light_on)
            || shoulder_light_on;
        let to_stalker = (stalker.pos + Vec3::Y * 1.6 - cam_pos).normalize_or_zero();
        let looking_at_stalker = stalker.active && stalker.emergence > 0.35
            && cam_pos.distance(stalker.pos) < 26.0
            && to_stalker.dot(fwd_3d) > 0.72;

        // Sanity drains in the dark, when looking at the Stalker, or in the deep trench
        if in_lit_tower {
            sanity = (sanity + 8.5 * dt).min(100.0);
        } else {
            let mut san_drain = 0.0_f32;
            if !has_light_on { san_drain += 0.42; }
            if looking_at_stalker { san_drain += 5.5; }
            if depth_now > 35.0 { san_drain += 1.4; }
            if san_drain > 0.0 {
                sanity = (sanity - san_drain * dt).max(0.0);
            } else {
                sanity = (sanity + 1.8 * dt).min(100.0);
            }
        }

        let (dragged, latched, jumped) = stalker.update_ai(
            dt, time, pos, fwd_3d, in_lit_tower, is_swimming, noise_level, stamina, sanity,
        );
        // Stalker: a wet growl whenever it starts stalking or hunting you, louder the closer it is.
        growl_cd = (growl_cd - dt).max(0.0);
        let st_mode = std::mem::discriminant(&stalker.mode);
        if st_mode != prev_stalker_mode && stalker.active && growl_cd <= 0.0 {
            let close = (1.0 - cam_pos.distance(stalker.pos) / 30.0).clamp(0.0, 1.0);
            match stalker.mode {
                entities::StalkerMode::TeaseStalk | entities::StalkerMode::Hunting
                | entities::StalkerMode::BackLatch | entities::StalkerMode::Dragging => {
                    audio.trigger_stalker_growl(close);
                    growl_cd = 4.0;
                }
                _ => {}
            }
        }
        prev_stalker_mode = st_mode;
        if jumped {
            audio.trigger_stalker_scream();
            cam_pitch = (cam_pitch + 0.24).clamp(-1.4, 1.4);
            sanity = (sanity - 16.0).max(0.0);
            health = (health - 10.0).max(1.0);
        }
        if latched {
            sanity = (sanity - 9.0 * dt).max(0.0);
            health = (health - 3.5 * dt).max(0.0);
            if is_key_pressed(KeyCode::Space) || mouse_delta.length() > 0.045 {
                stalker.drag_progress += 0.22;
            }
            if stalker.drag_progress >= 1.0 {
                stalker.mode = entities::StalkerMode::Lurking;
                stalker.scare_cooldown = 45.0;
                stalker.emergence = 0.0;
                status_toast = "Threw the Stalker off your back!".to_string();
                toast_timer = 2.5;
            }
        }
        if dragged {
            pos.x = pos.x.lerp(stalker.pos.x, (dt * 6.0).min(1.0));
            pos.z = pos.z.lerp(stalker.pos.z, (dt * 6.0).min(1.0));
            vel = Vec3::ZERO;
            eye_height = eye_height.lerp(0.36, (dt * 8.0).min(1.0));
            health = (health - 6.5 * dt).max(0.0);
            sanity = (sanity - 7.5 * dt).max(0.0);
            if is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::E) {
                stalker.drag_progress += 0.24;
            }
            if stalker.drag_progress >= 1.0 {
                stalker.mode = entities::StalkerMode::Lurking;
                stalker.aggression = 0.15;
                stalker.pos -= fwd_3d * 8.5;
                stalker.pos.y = ragdoll::DiverRagdoll::floor_at(stalker.pos);
                status_toast = "Broke free from the puddle grasp!".to_string();
                toast_timer = 2.8;
            }
        }

        if sonar_ping_timer > 0.0 {
            sonar_ping_timer = (sonar_ping_timer - dt).max(0.0);
        }
        if menu == MenuPage::None && is_swimming && is_key_pressed(KeyCode::V) && sonar_ping_timer <= 0.5 {
            let (s_dist, s_dir) = leviathan.trigger_sonar_ping(cam_pos);
            sonar_ping_timer = 3.2;
            let rel_x = s_dir.dot(right_3d);
            let rel_z = s_dir.dot(fwd_3d);
            let bearing = if rel_z > 0.5 { "AHEAD" } else if rel_z < -0.5 { "BEHIND" } else if rel_x > 0.0 { "STARBOARD" } else { "PORT" };
            let vert = if s_dir.y < -0.28 { "BELOW" } else if s_dir.y > 0.28 { "ABOVE" } else { "LEVEL" };
            sonar_readout = format!("HYDROPHONE PING: CONTACT {:.0}m {} ({})", s_dist, bearing, vert);
            audio.trigger_sonar();
        }

        let (lev_bit, lev_prox) = leviathan.update_ai(
            dt, time, cam_pos, vel, fwd_3d, is_swimming, noise_level, has_light_on, prev_light_on,
        );
        prev_light_on = has_light_on;
        // Leviathan: a far whale-like call when it starts hunting for you, a roar when it charges.
        let lv_mode = std::mem::discriminant(&leviathan.mode);
        if lv_mode != prev_lev_mode && leviathan.active {
            let close = (1.0 - cam_pos.distance(leviathan.pos) / 120.0).clamp(0.0, 1.0);
            match leviathan.mode {
                entities::LeviathanMode::Charge => audio.trigger_leviathan_roar(),
                entities::LeviathanMode::Investigate | entities::LeviathanMode::SearchArea
                | entities::LeviathanMode::SniffPass => audio.trigger_leviathan_call(close),
                _ => {}
            }
        }
        prev_lev_mode = lv_mode;
        if lev_bit {
            let knock = (cam_pos - leviathan.pos).normalize_or_zero();
            vel += knock * 14.0 + Vec3::Y * 3.0;
            cam_pitch = (cam_pitch + 0.35).clamp(-1.4, 1.4);
            health = (health - 42.0).max(0.0);
            sanity = (sanity - 22.0).max(0.0);
            stalker.jumpscare_flash = 1.0;
            audio.trigger_leviathan_roar();
            status_toast = "LEVIATHAN STRIKE! CUT LIGHTS & THRUSTERS!".to_string();
            toast_timer = 3.2;
        }

        let low_o2 = ((38.0 - oxygen) / 38.0).clamp(0.0, 1.0);
        let low_hp = ((45.0 - health) / 45.0).clamp(0.0, 1.0);
        let low_san = ((55.0 - sanity) / 55.0).clamp(0.0, 1.0);
        let abyss_dread = ((depth_now - 45.0) / 140.0).clamp(0.0, 0.75);
        let panic = low_o2.max(low_hp).max(low_san).max(abyss_dread).max(lev_prox).clamp(0.0, 1.0);
        audio.update_horror(dt, panic, depth_now);

        // Deep-trench & Leviathan proximity electrical interference flickers lights
        let flicker_hash = (time * 19.0).sin() * (time * 43.0).cos();
        let em_interf = depth_now > 75.0 || lev_prox > 0.25;
        let thresh = 0.94 - ((depth_now - 75.0).max(0.0) / 600.0).min(0.16) - lev_prox * 0.22;
        let glitch_off = em_interf && flicker_hash > thresh;

        let dpv_held = hotbar_slot == 1 && scooter.owned && !scooter.in_world;
        let dpv_light = dpv_held && scooter.light_on && !glitch_off;
        let any_light = (dpv_light || (!dpv_held && shoulder_light_on)) && !glitch_off;
        let light_origin = if dpv_light {
            cam_pos + fwd_3d * 0.65 - Vec3::Y * 0.25
        } else {
            shoulder_pos
        };
        atmo.begin_world_pass(
            cam_pos,
            light_origin,
            fwd_3d,
            is_swimming,
            any_light,
            if dpv_light { upgrades.light_boost() } else { 1.0 },
            test_beacon,
            rig.is_indoors(cam_pos),
            if !is_swimming { Some(&refl_rt.texture) } else { None },
        );
        atmo.set_textured(true);
        rig.draw();
        atmo.set_textured(false);
        ocean.draw_seabed_and_life(cam_pos);
        scooter_mesh.draw_world_scooter(&scooter);
        dummy_ragdoll.draw();
        stalker.stride_phase = time * 4.5;
        stalker.draw(time);

        leviathan.draw(time);
        if player_ragdoll.is_ragdoll { player_ragdoll.draw(); }
        atmo.end_world_pass();
        let (u_fog_c, u_fog_d) = if is_swimming {
            let t = ((-cam_pos.y).max(0.0) / 280.0).clamp(0.0, 1.0);
            (vec3(0.022, 0.125, 0.165).lerp(vec3(0.002, 0.008, 0.014), t), 0.024 + t * 0.026)
        } else {
            (vec3(0.022, 0.030, 0.044), 0.0115)
        };
        ocean.draw_surface_and_shafts(
            cam_pos,
            light_origin,
            fwd_3d,
            any_light,
            atmo.lightning_intensity,
            u_fog_c,
            u_fog_d,
            Vec3::ZERO,
            0.0,
            false,
        );

        let lh_ang = time * 0.45;
        let lh_center = vec3(-22.0, 50.55, -34.0);
        let lh_dir = vec3(lh_ang.cos(), -0.12, lh_ang.sin()).normalize();
        rig.draw_lantern_glass_and_fresnel(time);
        stalker.draw_glowing_eyes(time);
        leviathan.draw_glow(time);
        if !rig.is_indoors(cam_pos) {
            let beam_apex = lh_center + lh_dir * 4.25;
            atmo.draw_volumetric_beam(cam_pos, beam_apex, lh_dir, is_swimming, true, false);
        }
        if let Some((b_pos, b_dir)) = test_beacon {
            draw_flashlight_housing(b_pos, b_dir);
            atmo.draw_volumetric_beam(cam_pos, b_pos, b_dir, is_swimming, true, false);
        }
        if any_light {
            atmo.draw_volumetric_beam(cam_pos, light_origin, fwd_3d, is_swimming, false, dpv_light);
        }        atmo.draw_storm_sky_and_puddles(cam_pos, pos, speed, is_swimming);
        atmo.update_and_draw_particles(cam_pos, shoulder_pos, fwd_3d, is_swimming, shoulder_light_on, test_beacon, |p| rig.is_indoors(p), dt);

        unsafe {
            miniquad::gl::glClear(miniquad::gl::GL_DEPTH_BUFFER_BIT);
        }
        set_camera(&Camera3D {
            position: Vec3::ZERO,
            target: Vec3::NEG_Z,
            up: Vec3::Y,
            fovy: 55.0_f32.to_radians(),
            z_near: 0.01,
            z_far: 5.0,
            ..Default::default()
        });
        if hotbar_slot == 1 && scooter.owned && !scooter.in_world {
            let thrusting = is_swimming && speed > 1.5;
            scooter_mesh.draw_held_viewmodel(time, thrusting, scooter.prop_angle);
            vm.draw_scooter_hands(time, thrusting);
        } else {
            vm.draw(speed, is_swimming);
        }

        set_default_camera();
        atmo.draw_visor_vignette(head_under, wet_visor_timer, panic, time);
        if menu == MenuPage::None {
            let (sw, sh) = (screen_width(), screen_height());
            draw_circle(sw * 0.5, sh * 0.5, 2.0, Color::from_rgba(255, 255, 255, 190));

            let ore_txt = format!("Ores: {}/{}  |  Abyssal: {}", ores_collected, ORES_REQUIRED, rare_ores);
            let otw = measure_text(&ore_txt, None, 20, 1.0).width;
            draw_rectangle(16.0, 16.0, otw + 26.0, 30.0, Color::new(0.03, 0.06, 0.10, 0.80));
            draw_rectangle_lines(16.0, 16.0, otw + 26.0, 30.0, 1.2, Color::new(0.24, 0.68, 0.82, 0.82));
            draw_text(&ore_txt, 29.0, 37.0, 20.0, Color::new(0.65, 0.94, 1.0, 0.96));

            let bx = 18.0;
            let by = sh - 140.0;
            let bw = 210.0;
            draw_rectangle(bx - 6.0, by - 8.0, bw + 12.0, 124.0, Color::new(0.02, 0.05, 0.08, 0.78));
            let bars: [(&str, f32, Color); 4] = [
                ("HP", health, Color::new(0.86, 0.24, 0.28, 0.95)),
                (
                    if exhausted { "STM [EXHAUSTED]" } else { "STM" },
                    stamina,
                    if exhausted {
                        Color::new(0.65, 0.35, 0.18, 0.95)
                    } else {
                        Color::new(0.92, 0.76, 0.22, 0.95)
                    },
                ),
                ("O2", oxygen, Color::new(0.22, 0.84, 0.96, 0.95)),
                ("SANITY", sanity, Color::new(0.64, 0.34, 0.88, 0.95)),
            ];
            for (bi, (lbl, val, col)) in bars.iter().enumerate() {
                let ry = by + bi as f32 * 28.0;
                draw_rectangle(bx, ry, bw, 18.0, Color::new(0.08, 0.12, 0.16, 0.90));
                draw_rectangle(bx, ry, bw * (val / 100.0).clamp(0.0, 1.0), 18.0, *col);
                draw_text(lbl, bx + 6.0, ry + 14.0, 15.0, WHITE);
            }
            if stalker.mode == entities::StalkerMode::Dragging {
                let msg = "DRAGGED INTO PUDDLE! MASH [SPACE] OR WAIT FOR TEAMMATE [E]!";
                let mw = measure_text(msg, None, 22, 1.0).width;
                draw_text(msg, sw * 0.5 - mw * 0.5, sh * 0.35, 22.0, Color::new(1.0, 0.25, 0.25, 1.0));
            } else if stalker.mode == entities::StalkerMode::BackLatch {
                let msg = "SOMETHING IS ON YOUR BACK! SHAKE MOUSE OR MASH [SPACE]!";
                let mw = measure_text(msg, None, 22, 1.0).width;
                draw_text(msg, sw * 0.5 - mw * 0.5, sh * 0.35, 22.0, Color::new(1.0, 0.45, 0.18, 1.0));
            }
            if stalker.jumpscare_flash > 0.01 {
                let a = stalker.jumpscare_flash.clamp(0.0, 1.0) * 0.72;
                draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.45, 0.02, 0.03, a));
            }

            let depth_m = (-cam_pos.y).max(0.0);
            let crush_lim = (-upgrades.max_depth()).max(if gear == GearMode::DivingGear { 85.0 } else { 30.0 });
            let rx = sw - 238.0;
            draw_rectangle(rx - 6.0, by - 8.0, 226.0, 96.0, Color::new(0.02, 0.05, 0.08, 0.78));
            let d_col = if depth_m > crush_lim { RED } else { Color::new(0.75, 0.94, 1.0, 0.96) };
            draw_text(&format!("DEPTH: {:.0}m / -{:.0}m", depth_m, crush_lim), rx + 6.0, by + 16.0, 18.0, d_col);
            draw_text(
                if depth_m > crush_lim { "PRESSURE: CRITICAL!" } else { "PRESSURE: NOMINAL" },
                rx + 6.0,
                by + 44.0,
                16.0,
                d_col,
            );
            draw_rectangle(rx + 6.0, by + 58.0, 202.0, 16.0, Color::new(0.08, 0.12, 0.16, 0.90));
            draw_rectangle(rx + 6.0, by + 58.0, 202.0 * (noise_level / 100.0), 16.0, Color::new(0.95, 0.55, 0.18, 0.95));
            draw_text("NOISE", rx + 12.0, by + 71.0, 14.0, WHITE);

            let slot_w = 88.0;
            let hb_x = sw * 0.5 - (slot_w * 4.0 + 18.0) * 0.5;
            let hb_y = sh - 54.0;
            let slot_names = [
                "1: Hands",
                if scooter.owned && !scooter.in_world { "2: Scooter" } else { "2: ---" },
                "3: ---",
                "4: ---",
            ];
            for si in 0..4usize {
                let sx = hb_x + si as f32 * (slot_w + 6.0);
                let active = hotbar_slot == si;
                draw_rectangle(sx, hb_y, slot_w, 36.0, Color::new(0.03, 0.06, 0.10, 0.84));
                let b_col = if active {
                    Color::new(0.45, 0.88, 1.0, 0.98)
                } else {
                    Color::new(0.22, 0.36, 0.48, 0.75)
                };
                draw_rectangle_lines(sx, hb_y, slot_w, 36.0, if active { 2.0 } else { 1.2 }, b_col);
                draw_text(slot_names[si], sx + 8.0, hb_y + 23.0, 16.0, WHITE);
            }

            if blackout_alpha > 0.01 {
                draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, blackout_alpha.clamp(0.0, 1.0)));
            }
            if sonar_ping_timer > 0.01 {
                let sa = (sonar_ping_timer / 3.2).clamp(0.0, 1.0);
                let sw_txt = measure_text(&sonar_readout, None, 18, 1.0).width;
                draw_text(&sonar_readout, sw * 0.5 - sw_txt * 0.5, 68.0, 18.0, Color::new(0.24, 0.92, 0.88, sa));
            }
            if flashbang_alpha > 0.01 {
                draw_rectangle(0.0, 0.0, sw, sh, Color::new(1.0, 1.0, 1.0, flashbang_alpha.clamp(0.0, 1.0)));
            }

            if let Some(ref prompt) = active_interact_prompt {
                let tw = measure_text(prompt, None, 21, 1.0).width;
                let pill_w = tw + 56.0;
                let pill_h = 34.0;
                let px = sw * 0.5 - pill_w * 0.5;
                let py = sh * 0.56;
                draw_rectangle(px, py, pill_w, pill_h, Color::new(0.04, 0.07, 0.11, 0.88));
                draw_rectangle_lines(px, py, pill_w, pill_h, 1.5, Color::new(0.32, 0.58, 0.78, 0.90));
                draw_rectangle(px + 8.0, py + 5.0, 24.0, 24.0, Color::new(0.14, 0.24, 0.36, 0.95));
                draw_rectangle_lines(px + 8.0, py + 5.0, 24.0, 24.0, 1.2, Color::new(0.75, 0.92, 1.0, 0.95));
                draw_text("E", px + 14.5, py + 23.0, 20.0, WHITE);
                draw_text(prompt, px + 40.0, py + 23.0, 21.0, Color::new(0.92, 0.97, 1.0, 0.98));
            }
            if toast_timer > 0.0 && !status_toast.is_empty() {
                let tw = measure_text(&status_toast, None, 21, 1.0).width;
                let px = sw * 0.5 - tw * 0.5 - 16.0;
                let py = sh * 0.63;
                draw_rectangle(px, py, tw + 32.0, 32.0, Color::new(0.03, 0.06, 0.10, 0.88));
                draw_rectangle_lines(px, py, tw + 32.0, 32.0, 1.5, Color::new(0.35, 0.68, 0.88, 0.85));
                draw_text(&status_toast, px + 16.0, py + 22.0, 21.0, Color::new(0.78, 0.96, 1.0, 0.98));
            }
        } else {
            draw_pause_menu(&mut menu, &mut gender, &mut gear, &mut vm, &mut mouse_sens, &mut invert_y);
        }

        if UI_CLICKED.swap(false, Ordering::Relaxed) { audio.trigger_menu_click(); }
        next_frame().await;
    }
}

/// What the player's feet are on, and the puddle depth there (0 if none).
/// `climb` is the height change since the last step (stairs).
fn step_surface(rig: &RigWorld, pos: Vec3, climb: f32) -> (Surface, f32) {
    if rig.is_indoors(pos + Vec3::Y * 0.5) {
        return (if climb.abs() > 0.08 { Surface::Stairs } else { Surface::Wood }, 0.0);
    }
    // The pier deck (x 10..14, z 24..59, deck top at y 3.2).
    if pos.x >= 9.9 && pos.x <= 14.1 && pos.z >= 23.8 && pos.z <= 59.6 && (pos.y - 3.2).abs() < 0.35 {
        return (Surface::Board, 0.0);
    }
    let th = terrain_height(pos.x, pos.z);
    if (pos.y - th).abs() > 0.3 {
        // Standing on a built structure outdoors: the lighthouse gallery and walkways are timber.
        return (if pos.y > 8.0 { Surface::Board } else { Surface::Rock }, 0.0);
    }
    let depth = HorrorAtmosphere::puddle_depth_at(pos.x, pos.z);
    if depth > 0.005 {
        return (Surface::Puddle, depth);
    }
    let slope = (terrain_height(pos.x + 0.8, pos.z) - terrain_height(pos.x - 0.8, pos.z)).abs()
        + (terrain_height(pos.x, pos.z + 0.8) - terrain_height(pos.x, pos.z - 0.8)).abs();
    (if slope > 0.9 { Surface::Rock } else { Surface::Dirt }, 0.0)
}

fn ui_button(x: f32, y: f32, w: f32, h: f32, label: &str) -> bool {
    let (mx, my) = mouse_position();
    let hovered = mx >= x && mx <= x + w && my >= y && my <= y + h;
    let bg = if hovered { Color::from_rgba(56, 118, 168, 245) } else { Color::from_rgba(34, 44, 58, 235) };
    draw_rectangle(x, y, w, h, bg);
    draw_rectangle_lines(x, y, w, h, 2.0, Color::from_rgba(110, 185, 235, 255));
    draw_text(label, x + 20.0, y + h * 0.64, 23.0, WHITE);
    let clicked = hovered && is_mouse_button_pressed(MouseButton::Left);
    if clicked { UI_CLICKED.store(true, Ordering::Relaxed); }
    clicked
}

fn draw_pause_menu(menu: &mut MenuPage, gender: &mut Gender, gear: &mut GearMode, vm: &mut FirstPersonViewmodel, sens: &mut f32, invert_y: &mut bool) {
    let (sw, sh) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, sw, sh, Color::from_rgba(8, 12, 18, 185));
    let px = sw * 0.5 - 200.0;
    let py = sh * 0.5 - 190.0;
    draw_rectangle(px, py, 400.0, 380.0, Color::from_rgba(22, 28, 38, 245));
    draw_rectangle_lines(px, py, 400.0, 380.0, 2.0, Color::from_rgba(90, 165, 220, 255));

    match *menu {
        MenuPage::Main => {
            draw_text("TIDEFALL: NULL REACH", px + 55.0, py + 45.0, 28.0, Color::from_rgba(130, 215, 255, 255));
            if ui_button(px + 40.0, py + 80.0, 320.0, 52.0, "Resume") {
                *menu = MenuPage::None; set_cursor_grab(true); show_mouse(false);
            }
            if ui_button(px + 40.0, py + 148.0, 320.0, 52.0, "Settings") { *menu = MenuPage::Settings; }
            if ui_button(px + 40.0, py + 216.0, 320.0, 52.0, "Controls") { *menu = MenuPage::Controls; }
            if ui_button(px + 40.0, py + 284.0, 320.0, 52.0, "Exit Game") { std::process::exit(0); }
        }
        MenuPage::Settings => {
            draw_text("SETTINGS", px + 135.0, py + 45.0, 28.0, WHITE);
            if ui_button(px + 40.0, py + 75.0, 320.0, 48.0, &format!("Preset: {:?}", *gender)) {
                *gender = if *gender == Gender::Male { Gender::Female } else { Gender::Male };
                vm.set_appearance(*gender, *gear);
            }
            if ui_button(px + 40.0, py + 135.0, 320.0, 48.0, &format!("Gear: {:?}", *gear)) {
                *gear = if *gear == GearMode::SurfaceWetsuit { GearMode::DivingGear } else { GearMode::SurfaceWetsuit };
                vm.set_appearance(*gender, *gear);
            }
            if ui_button(px + 40.0, py + 195.0, 320.0, 48.0, &format!("Mouse Sens: {:.1}", *sens)) {
                *sens = if *sens >= 4.4 { 1.4 } else { *sens + 0.5 };
            }
            if ui_button(px + 40.0, py + 255.0, 320.0, 48.0, &format!("Invert Y: {}", if *invert_y { "ON" } else { "OFF" })) {
                *invert_y = !*invert_y;
            }
            if ui_button(px + 40.0, py + 315.0, 320.0, 46.0, "< Back") { *menu = MenuPage::Main; }
        }
        MenuPage::Controls => {
            draw_text("CONTROLS", px + 130.0, py + 45.0, 28.0, WHITE);
            let lines = [
                "WASD : Move  |  Shift : Sprint",
                "Space : Jump  |  C / Ctrl : Crouch",
                "1 - 3 : Hands / Scanner / Speargun  |  F : Light",
                "G : Male/Female  |  B : Dive Gloves",
                "V : Toggle Underwater Swim Motion",
                "ESC : Open / Close Menu",
            ];
            for (i, line) in lines.iter().enumerate() {
                draw_text(line, px + 34.0, py + 92.0 + i as f32 * 32.0, 19.0, LIGHTGRAY);
            }
            if ui_button(px + 40.0, py + 312.0, 320.0, 48.0, "< Back") { *menu = MenuPage::Main; }
        }
        MenuPage::None => {}
    }
}



























































