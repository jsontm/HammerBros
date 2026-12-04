use std::f32::consts::PI;

use crate::geometry::{
    angle_difference, clamp, ColorRgba, Vec2, CRIMSON, GOLD, ORANGE, REVIVE_GREEN, TURQUOISE,
    WALL_THICKNESS, WHITE,
};
use crate::hammer::{HAMMER_DAMAGE, HAMMER_KNOCKBACK, HAMMER_REACH};
use crate::input::{InputState, PlayerInput};
use crate::monster::{BossChargeState, Monster, MonsterKind};
use crate::particle::{FloatingText, Particle};
use crate::player::{Player, PLAYER_DIMENSIONS, PLAYER_REVIVE_RADIUS};

pub const DEFAULT_ARENA_WIDTH: f32 = 1200.0;
pub const DEFAULT_ARENA_HEIGHT: f32 = 720.0;
pub const TOTAL_WAVES: usize = 10;
pub const MIN_SPAWN_PLAYER_DISTANCE: f32 = 230.0;
pub const WAVE_BANNER_DURATION: f32 = 1.65;
pub const BOT_HAMMER_DAMAGE_MULTIPLIER: f32 = 0.20;

const MAX_DT: f32 = 0.05;
const EDGE_SPAWN_MARGIN: f32 = 8.0;
const EDGE_SPAWN_ATTEMPTS: usize = 36;
const MONSTER_SEPARATION_STRENGTH: f32 = 180.0;
const SCREEN_SHAKE_DECAY: f32 = 28.0;
const DEFAULT_RNG_SEED: u64 = 0x5EED_CAFE_BAAD_F00D;
const BOT_HAMMER_KNOCKBACK_MULTIPLIER: f32 = 0.65;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamePhase {
    Title,
    WaveBanner,
    Playing,
    Paused,
    Victory,
    GameOver,
}

impl GamePhase {
    pub fn as_str(&self) -> &'static str {
        match self {
            GamePhase::Title => "title",
            GamePhase::WaveBanner => "wave_banner",
            GamePhase::Playing => "playing",
            GamePhase::Paused => "paused",
            GamePhase::Victory => "victory",
            GamePhase::GameOver => "game_over",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundEvent {
    HammerSwing,
    MonsterHit,
    MonsterDefeat,
    PlayerHurt,
    PlayerDown,
    PlayerRevive,
    WaveStart,
    BossCharge,
    BossSummon,
    Victory,
    GameOver,
}

impl SoundEvent {
    pub fn as_str(&self) -> &'static str {
        match self {
            SoundEvent::HammerSwing => "hammer_swing",
            SoundEvent::MonsterHit => "monster_hit",
            SoundEvent::MonsterDefeat => "monster_defeat",
            SoundEvent::PlayerHurt => "player_hurt",
            SoundEvent::PlayerDown => "player_down",
            SoundEvent::PlayerRevive => "player_revive",
            SoundEvent::WaveStart => "wave_start",
            SoundEvent::BossCharge => "boss_charge",
            SoundEvent::BossSummon => "boss_summon",
            SoundEvent::Victory => "victory",
            SoundEvent::GameOver => "game_over",
        }
    }
}

#[derive(Debug, Clone)]
struct XorShift64Star {
    state: u64,
}

impl XorShift64Star {
    fn new(seed: u64) -> XorShift64Star {
        let initial: u64 = if seed == 0 { DEFAULT_RNG_SEED } else { seed };
        XorShift64Star { state: initial }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x: u64 = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_f32(&mut self) -> f32 {
        let bits: u32 = (self.next_u64() >> 40) as u32;
        (bits as f32) / ((1u32 << 24) as f32)
    }

    fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }
}

pub struct WaveDefinition {
    pub name: &'static str,
    pub slimes: usize,
    pub goblins: usize,
    pub brutes: usize,
    pub bosses: usize,
}

pub fn wave_definition(wave_number: usize) -> WaveDefinition {
    match wave_number {
        1 => WaveDefinition {
            name: "Slime Cellar",
            slimes: 6,
            goblins: 0,
            brutes: 0,
            bosses: 0,
        },
        2 => WaveDefinition {
            name: "Goblin Ambush",
            slimes: 5,
            goblins: 4,
            brutes: 0,
            bosses: 0,
        },
        3 => WaveDefinition {
            name: "Brute Force",
            slimes: 4,
            goblins: 4,
            brutes: 2,
            bosses: 0,
        },
        4 => WaveDefinition {
            name: "Monster Mash",
            slimes: 5,
            goblins: 5,
            brutes: 4,
            bosses: 0,
        },
        5 => WaveDefinition {
            name: "Dread Ogre",
            slimes: 3,
            goblins: 2,
            brutes: 0,
            bosses: 1,
        },
        6 => WaveDefinition {
            name: "Goblin Rush",
            slimes: 3,
            goblins: 9,
            brutes: 2,
            bosses: 0,
        },
        7 => WaveDefinition {
            name: "Iron Phalanx",
            slimes: 4,
            goblins: 4,
            brutes: 6,
            bosses: 0,
        },
        8 => WaveDefinition {
            name: "Dungeon Swarm",
            slimes: 8,
            goblins: 7,
            brutes: 5,
            bosses: 0,
        },
        9 => WaveDefinition {
            name: "Ogre Vanguard",
            slimes: 0,
            goblins: 4,
            brutes: 4,
            bosses: 1,
        },
        _ => WaveDefinition {
            name: "Final Wave: Twin Dread Ogres",
            slimes: 4,
            goblins: 4,
            brutes: 0,
            bosses: 2,
        },
    }
}

#[derive(Debug, Clone)]
pub struct GameState {
    pub arena_width: f32,
    pub arena_height: f32,
    pub players: [Player; 2],
    pub monsters: Vec<Monster>,
    pub particles: Vec<Particle>,
    pub floating_texts: Vec<FloatingText>,
    pub phase: GamePhase,
    pub wave: usize,
    pub wave_banner_timer: f32,
    pub elapsed_time: f32,
    pub p2_ai_enabled: bool,
    pub mobile_mode: bool,
    pub screen_shake: f32,
    pub shake_offset: Vec2,
    next_monster_id: u32,
    rng: XorShift64Star,
    prev_input: InputState,
    sound_events: Vec<SoundEvent>,
}

impl GameState {
    pub fn new(arena_width: f32, arena_height: f32) -> GameState {
        let (p1_x, p1_y): (f32, f32) = Self::default_player_spawn(arena_width, arena_height, 1);
        let (p2_x, p2_y): (f32, f32) = Self::default_player_spawn(arena_width, arena_height, 2);

        let player1: Player = Player::new(1, "Bro 1", p1_x, p1_y, TURQUOISE);
        let player2: Player = Player::new(2, "Bro 2", p2_x, p2_y, ORANGE);

        GameState {
            arena_width,
            arena_height,
            players: [player1, player2],
            monsters: Vec::new(),
            particles: Vec::new(),
            floating_texts: Vec::new(),
            phase: GamePhase::Title,
            wave: 1,
            wave_banner_timer: 0.0,
            elapsed_time: 0.0,
            p2_ai_enabled: true,
            mobile_mode: false,
            screen_shake: 0.0,
            shake_offset: Vec2::zero(),
            next_monster_id: 1,
            rng: XorShift64Star::new(DEFAULT_RNG_SEED),
            prev_input: InputState::default(),
            sound_events: Vec::new(),
        }
    }

    pub fn with_default_arena() -> GameState {
        GameState::new(DEFAULT_ARENA_WIDTH, DEFAULT_ARENA_HEIGHT)
    }

    fn default_player_spawn(arena_width: f32, arena_height: f32, player_id: u8) -> (f32, f32) {
        let center_y: f32 = (arena_height - PLAYER_DIMENSIONS) * 0.5;
        let offset_x: f32 = (arena_width * 0.14).max(70.0);
        let center_x: f32 = (arena_width - PLAYER_DIMENSIONS) * 0.5;

        if player_id == 1 {
            (center_x - offset_x, center_y)
        } else {
            (center_x + offset_x, center_y)
        }
    }

    pub fn team_score(&self) -> u32 {
        self.players[0].score + self.players[1].score
    }

    pub fn monsters_remaining(&self) -> usize {
        self.monsters.len()
    }

    pub fn wave_title(&self) -> &'static str {
        wave_definition(self.wave).name
    }

    pub fn boss(&self) -> Option<&Monster> {
        self.monsters
            .iter()
            .find(|monster| monster.kind == MonsterKind::Boss && monster.is_alive())
    }

    pub fn boss_health_summary(&self) -> Option<(f32, f32, usize)> {
        let mut total_health: f32 = 0.0;
        let mut total_max_health: f32 = 0.0;
        let mut count: usize = 0;

        for monster in self.monsters.iter() {
            if monster.kind == MonsterKind::Boss && monster.is_alive() {
                total_health += monster.health;
                total_max_health += monster.max_health;
                count += 1;
            }
        }

        if count > 0 {
            Some((total_health, total_max_health, count))
        } else {
            None
        }
    }

    pub fn drain_sound_events(&mut self) -> Vec<SoundEvent> {
        std::mem::take(&mut self.sound_events)
    }

    pub fn set_mobile_mode(&mut self, enabled: bool) {
        self.mobile_mode = enabled;
        if enabled {
            self.p2_ai_enabled = true;
        }
    }

    pub fn is_mobile_mode(&self) -> bool {
        self.mobile_mode
    }

    pub fn set_p2_ai(&mut self, enabled: bool) {
        if self.mobile_mode {
            self.p2_ai_enabled = true;
            return;
        }
        self.p2_ai_enabled = enabled;
    }

    pub fn toggle_p2_ai(&mut self) {
        if self.mobile_mode {
            self.p2_ai_enabled = true;
            return;
        }
        self.p2_ai_enabled = !self.p2_ai_enabled;
        let label: &str = if self.p2_ai_enabled {
            "BOT BRO ON"
        } else {
            "2P LOCAL"
        };
        let pos: Vec2 = self.players[1].center() + Vec2::new(0.0, -26.0);
        self.spawn_floating_text(pos, label.to_string(), ORANGE, 1.0, 1.0);
    }

    pub fn toggle_pause(&mut self) {
        match self.phase {
            GamePhase::Playing => self.phase = GamePhase::Paused,
            GamePhase::Paused => self.phase = GamePhase::Playing,
            _ => {}
        }
    }

    pub fn start_game(&mut self) {
        if self.phase == GamePhase::Title {
            self.begin_run();
        }
    }

    pub fn restart(&mut self) {
        self.begin_run();
    }

    fn begin_run(&mut self) {
        let (p1_x, p1_y): (f32, f32) =
            Self::default_player_spawn(self.arena_width, self.arena_height, 1);
        let (p2_x, p2_y): (f32, f32) =
            Self::default_player_spawn(self.arena_width, self.arena_height, 2);

        self.players[0].reset(p1_x, p1_y);
        self.players[1].reset(p2_x, p2_y);
        self.monsters.clear();
        self.particles.clear();
        self.floating_texts.clear();
        self.wave = 1;
        self.phase = GamePhase::WaveBanner;
        self.wave_banner_timer = WAVE_BANNER_DURATION;
        self.screen_shake = 0.0;
        self.shake_offset = Vec2::zero();
        self.next_monster_id = 1;
        self.rng = XorShift64Star::new(DEFAULT_RNG_SEED);
        self.sound_events.push(SoundEvent::WaveStart);
    }

    pub fn spawn_monster_at(&mut self, kind: MonsterKind, x: f32, y: f32) -> u32 {
        let id: u32 = self.next_monster_id;
        self.next_monster_id += 1;
        let mut monster: Monster = Monster::new(id, kind, x, y);
        monster.arena_bounds(self.arena_width, self.arena_height);
        self.monsters.push(monster);
        id
    }

    pub fn spawn_monster_at_edge(&mut self, kind: MonsterKind) -> u32 {
        let size: f32 = kind.size();
        let min_x: f32 = WALL_THICKNESS + EDGE_SPAWN_MARGIN;
        let min_y: f32 = WALL_THICKNESS + EDGE_SPAWN_MARGIN;
        let max_x: f32 = (self.arena_width - WALL_THICKNESS - EDGE_SPAWN_MARGIN - size).max(min_x);
        let max_y: f32 = (self.arena_height - WALL_THICKNESS - EDGE_SPAWN_MARGIN - size).max(min_y);

        let mut best_pos: Vec2 = Vec2::new(min_x, min_y);
        let mut best_min_dist: f32 = -1.0;

        for _ in 0..EDGE_SPAWN_ATTEMPTS {
            let edge: u64 = self.rng.next_u64() % 4;
            let candidate: Vec2 = match edge {
                0 => Vec2::new(self.rng.range_f32(min_x, max_x), min_y),
                1 => Vec2::new(self.rng.range_f32(min_x, max_x), max_y),
                2 => Vec2::new(min_x, self.rng.range_f32(min_y, max_y)),
                _ => Vec2::new(max_x, self.rng.range_f32(min_y, max_y)),
            };

            let center: Vec2 = Vec2::new(candidate.x + size * 0.5, candidate.y + size * 0.5);
            let min_player_dist: f32 = self.min_distance_to_players(center);

            if min_player_dist >= MIN_SPAWN_PLAYER_DISTANCE {
                return self.spawn_monster_at(kind, candidate.x, candidate.y);
            }

            if min_player_dist > best_min_dist {
                best_min_dist = min_player_dist;
                best_pos = candidate;
            }
        }

        self.spawn_monster_at(kind, best_pos.x, best_pos.y)
    }

    fn min_distance_to_players(&self, point: Vec2) -> f32 {
        let mut min_dist: f32 = f32::MAX;
        let any_alive: bool = self.players.iter().any(|player| player.is_alive());

        for player in self.players.iter() {
            if !any_alive || player.is_alive() {
                let dist: f32 = point.distance_to(player.center());
                if dist < min_dist {
                    min_dist = dist;
                }
            }
        }

        min_dist
    }

    fn spawn_current_wave(&mut self) {
        let definition: WaveDefinition = wave_definition(self.wave);

        for _ in 0..definition.bosses {
            self.spawn_monster_at_edge(MonsterKind::Boss);
        }
        for _ in 0..definition.brutes {
            self.spawn_monster_at_edge(MonsterKind::Brute);
        }
        for _ in 0..definition.goblins {
            self.spawn_monster_at_edge(MonsterKind::Goblin);
        }
        for _ in 0..definition.slimes {
            self.spawn_monster_at_edge(MonsterKind::Slime);
        }
    }

    pub fn update(&mut self, dt_raw: f32, input: InputState) {
        let dt: f32 = clamp(dt_raw, 0.0, MAX_DT);
        self.elapsed_time += dt;

        let start_pressed: bool = input.start && !self.prev_input.start;
        let restart_pressed: bool = input.restart && !self.prev_input.restart;
        let toggle_ai_pressed: bool = input.toggle_ai && !self.prev_input.toggle_ai;
        let pause_pressed: bool = input.pause && !self.prev_input.pause;

        if toggle_ai_pressed && !self.mobile_mode {
            self.toggle_p2_ai();
        }

        let human_p2_active: bool = input.player2.movement_axis().length_squared() > 0.0
            || (input.player2.swing && !self.prev_input.player2.swing);
        if !self.mobile_mode
            && self.p2_ai_enabled
            && (self.phase == GamePhase::Playing || self.phase == GamePhase::WaveBanner)
            && human_p2_active
        {
            self.p2_ai_enabled = false;
            let pos: Vec2 = self.players[1].center() + Vec2::new(0.0, -26.0);
            self.spawn_floating_text(pos, String::from("P2 JOINED!"), ORANGE, 1.2, 1.1);
        }

        if restart_pressed && self.phase != GamePhase::Title {
            self.restart();
            self.prev_input = input;
            return;
        }

        match self.phase {
            GamePhase::Title => {
                if start_pressed {
                    self.start_game();
                }
                self.update_effects(dt);
            }
            GamePhase::Paused => {
                if pause_pressed {
                    self.phase = GamePhase::Playing;
                }
            }
            GamePhase::Victory | GamePhase::GameOver => {
                self.update_effects(dt);
            }
            GamePhase::WaveBanner => {
                self.update_players_movement_and_swings(dt, input);
                self.update_effects(dt);
                self.wave_banner_timer -= dt;
                if self.wave_banner_timer <= 0.0 {
                    self.wave_banner_timer = 0.0;
                    self.phase = GamePhase::Playing;
                    self.spawn_current_wave();
                }
            }
            GamePhase::Playing => {
                if pause_pressed {
                    self.phase = GamePhase::Paused;
                    self.prev_input = input;
                    return;
                }

                self.update_players_movement_and_swings(dt, input);
                self.resolve_hammer_hits();
                self.update_monsters(dt);
                self.separate_monsters(dt);
                self.resolve_monster_player_collisions();
                self.update_buddy_revive(dt);
                self.update_effects(dt);
                self.check_wave_and_end_conditions();
            }
        }

        self.prev_input = input;
    }

    fn update_players_movement_and_swings(&mut self, dt: f32, input: InputState) {
        let p2_input: PlayerInput = if self.p2_ai_enabled {
            self.compute_bot_bro_input()
        } else {
            input.player2
        };

        let player_inputs: [PlayerInput; 2] = [input.player1, p2_input];

        for index in 0..2 {
            self.players[index].apply_movement(player_inputs[index], dt);
            if player_inputs[index].swing && self.players[index].swing_hammer() {
                self.sound_events.push(SoundEvent::HammerSwing);
            }
            self.players[index].update_timers(dt);
            self.players[index].arena_bounds(self.arena_width, self.arena_height);
        }

        let (left_slice, right_slice): (&mut [Player], &mut [Player]) =
            self.players.split_at_mut(1);
        let collided: bool =
            Player::resolve_player_collision(&mut left_slice[0], &mut right_slice[0]);
        if collided {
            left_slice[0].arena_bounds(self.arena_width, self.arena_height);
            right_slice[0].arena_bounds(self.arena_width, self.arena_height);
        }
    }

    fn compute_bot_bro_input(&self) -> PlayerInput {
        let bot: &Player = &self.players[1];
        let buddy: &Player = &self.players[0];

        if bot.is_downed() {
            return PlayerInput::default();
        }

        let bot_center: Vec2 = bot.center();

        // Priority 1: Revive downed Bro 1 while defending against nearby threats.
        if buddy.is_downed() {
            let buddy_center: Vec2 = buddy.center();
            let to_buddy: Vec2 = buddy_center - bot_center;
            let dist_to_buddy: f32 = to_buddy.length();

            let mut bot_input: PlayerInput = if dist_to_buddy > PLAYER_REVIVE_RADIUS * 0.55 {
                Self::steer_toward(to_buddy)
            } else {
                PlayerInput::default()
            };

            if let Some(nearest) = self.find_nearest_monster(bot_center) {
                let to_monster: Vec2 = nearest.center() - bot_center;
                if to_monster.length() <= HAMMER_REACH + nearest.radius() + 14.0 {
                    if dist_to_buddy <= PLAYER_REVIVE_RADIUS * 0.85 {
                        bot_input = Self::steer_toward(to_monster);
                    }
                    bot_input.swing = true;
                }
            }

            return bot_input;
        }

        // Priority 2: Engage the closest monster with directional hammer strikes.
        let target_monster: Option<&Monster> = self.find_nearest_monster(bot_center);
        let monster: &Monster = match target_monster {
            Some(found) => found,
            None => {
                let home: Vec2 = Vec2::new(self.arena_width * 0.62, self.arena_height * 0.5);
                let to_home: Vec2 = home - bot_center;
                if to_home.length() > 36.0 {
                    return Self::steer_toward(to_home);
                }
                return PlayerInput::default();
            }
        };

        let to_monster: Vec2 = monster.center() - bot_center;
        let distance: f32 = to_monster.length();
        let ideal_range: f32 = HAMMER_REACH * 0.78 + monster.radius() * 0.5;
        let swing_range: f32 = HAMMER_REACH + monster.radius() + 8.0;

        // Sidestep slightly when a Dread Ogre is mid-charge right toward Bot Bro.
        if let BossChargeState::Charging { dir, .. } = monster.charge_state {
            if distance < 220.0 {
                let perp: Vec2 = Vec2::new(-dir.y, dir.x);
                let mut dodge: PlayerInput = Self::steer_toward(perp);
                dodge.swing = distance <= swing_range;
                return dodge;
            }
        }

        let mut bot_input: PlayerInput = if distance > ideal_range {
            Self::steer_toward(to_monster)
        } else if distance < monster.radius() + 20.0 {
            Self::steer_toward(to_monster * -1.0)
        } else {
            PlayerInput::default()
        };

        let desired_angle: f32 = to_monster.angle();
        let facing_diff: f32 = angle_difference(bot.facing.angle(), desired_angle).abs();
        if distance <= swing_range {
            if facing_diff > 0.65 {
                bot_input = Self::steer_toward(to_monster);
            }
            bot_input.swing = true;
        }

        bot_input
    }

    fn steer_toward(delta: Vec2) -> PlayerInput {
        let mut input: PlayerInput = PlayerInput::default();
        let deadzone: f32 = 10.0;

        if delta.x < -deadzone {
            input.left = true;
        } else if delta.x > deadzone {
            input.right = true;
        }

        if delta.y < -deadzone {
            input.up = true;
        } else if delta.y > deadzone {
            input.down = true;
        }

        input
    }

    fn find_nearest_monster(&self, origin: Vec2) -> Option<&Monster> {
        let mut nearest: Option<&Monster> = None;
        let mut best_dist: f32 = f32::MAX;

        for monster in self.monsters.iter() {
            if !monster.is_alive() {
                continue;
            }
            let dist: f32 = origin.distance_to(monster.center());
            if dist < best_dist {
                best_dist = dist;
                nearest = Some(monster);
            }
        }

        nearest
    }

    fn resolve_hammer_hits(&mut self) {
        let mut pending_summons: Vec<MonsterKind> = Vec::new();
        let mut pending_particles: Vec<(Vec2, ColorRgba, usize, f32)> = Vec::new();
        let mut pending_texts: Vec<(Vec2, String, ColorRgba, f32)> = Vec::new();
        let mut shake_to_add: f32 = 0.0;

        for player_index in 0..2 {
            if !self.players[player_index].is_alive()
                || !self.players[player_index].hammer.is_swinging()
            {
                continue;
            }

            let origin: Vec2 = self.players[player_index].center();
            let player_color: ColorRgba = self.players[player_index].color;

            for monster in self.monsters.iter_mut() {
                if !monster.is_alive() {
                    continue;
                }
                if self.players[player_index].hammer.has_hit(monster.id) {
                    continue;
                }
                if !self.players[player_index]
                    .hammer
                    .hits_target(origin, monster.bounds())
                {
                    continue;
                }

                self.players[player_index].hammer.mark_hit(monster.id);

                let is_bot_bro: bool = player_index == 1 && self.p2_ai_enabled;
                let damage: f32 = if is_bot_bro {
                    HAMMER_DAMAGE * BOT_HAMMER_DAMAGE_MULTIPLIER
                } else {
                    HAMMER_DAMAGE
                };
                let knockback: f32 = if is_bot_bro {
                    HAMMER_KNOCKBACK * BOT_HAMMER_KNOCKBACK_MULTIPLIER
                } else {
                    HAMMER_KNOCKBACK
                };

                let monster_center: Vec2 = monster.center();
                let knockback_dir: Vec2 = (monster_center - origin).normalized();
                let killed: bool = monster.apply_hit(damage, knockback_dir, knockback);

                if killed {
                    let awarded: u32 =
                        self.players[player_index].add_smash_score(monster.kind.score_value());
                    let multiplier: u32 = self.players[player_index].combo_multiplier();
                    let label: String = if multiplier > 1 {
                        format!("+{} x{}!", awarded, multiplier)
                    } else {
                        format!("+{}", awarded)
                    };

                    pending_texts.push((monster_center, label, GOLD, 1.15));
                    pending_particles.push((monster_center, monster.kind.color(), 14, 240.0));
                    pending_particles.push((monster_center, player_color, 6, 180.0));
                    self.sound_events.push(SoundEvent::MonsterDefeat);
                    shake_to_add = shake_to_add.max(if monster.kind == MonsterKind::Boss {
                        16.0
                    } else {
                        7.5
                    });
                } else {
                    pending_particles.push((monster_center, WHITE, 7, 170.0));
                    pending_particles.push((monster_center, monster.kind.color(), 5, 140.0));
                    self.sound_events.push(SoundEvent::MonsterHit);
                    shake_to_add = shake_to_add.max(if is_bot_bro { 1.5 } else { 4.5 });

                    let summons: Vec<MonsterKind> = monster.take_pending_summons();
                    if !summons.is_empty() {
                        pending_texts.push((
                            monster_center + Vec2::new(0.0, -38.0),
                            String::from("OGRE SUMMONS!"),
                            CRIMSON,
                            1.3,
                        ));
                        self.sound_events.push(SoundEvent::BossSummon);
                        shake_to_add = shake_to_add.max(11.0);
                        pending_summons.extend(summons);
                    }
                }
            }
        }

        self.monsters.retain(|monster| monster.is_alive());

        for (pos, color, count, speed) in pending_particles {
            self.spawn_particle_burst(pos, color, count, speed);
        }
        for (pos, text, color, scale) in pending_texts {
            self.spawn_floating_text(pos, text, color, 0.95, scale);
        }
        for kind in pending_summons {
            self.spawn_monster_at_edge(kind);
        }
        if shake_to_add > 0.0 {
            self.add_screen_shake(shake_to_add);
        }
    }

    fn update_monsters(&mut self, dt: f32) {
        let alive_targets: Vec<Vec2> = self
            .players
            .iter()
            .filter(|player| player.is_alive())
            .map(|player| player.center())
            .collect();

        let arena_width: f32 = self.arena_width;
        let arena_height: f32 = self.arena_height;
        let mut boss_charged: bool = false;

        for monster in self.monsters.iter_mut() {
            let monster_center: Vec2 = monster.center();
            let nearest_target: Option<Vec2> = alive_targets.iter().copied().min_by(|a, b| {
                let da: f32 = monster_center.distance_to(*a);
                let db: f32 = monster_center.distance_to(*b);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            });

            if monster.update(dt, nearest_target, arena_width, arena_height) {
                boss_charged = true;
            }
        }

        if boss_charged {
            self.sound_events.push(SoundEvent::BossCharge);
            self.add_screen_shake(9.0);
        }
    }

    fn separate_monsters(&mut self, dt: f32) {
        let count: usize = self.monsters.len();
        if count < 2 {
            return;
        }

        let mut offsets: Vec<Vec2> = vec![Vec2::zero(); count];

        for i in 0..count {
            for j in (i + 1)..count {
                let c_i: Vec2 = self.monsters[i].center();
                let c_j: Vec2 = self.monsters[j].center();
                let delta: Vec2 = c_j - c_i;
                let dist: f32 = delta.length();
                let min_dist: f32 = (self.monsters[i].radius() + self.monsters[j].radius()) * 0.92;

                if dist < min_dist {
                    let push_dir: Vec2 = if dist > 0.01 {
                        Vec2::new(delta.x / dist, delta.y / dist)
                    } else {
                        Vec2::new(1.0, 0.0)
                    };
                    let overlap: f32 = min_dist - dist;
                    let push: Vec2 = push_dir
                        * (overlap * MONSTER_SEPARATION_STRENGTH * dt * 0.05).min(overlap * 0.5);
                    offsets[i] -= push;
                    offsets[j] += push;
                }
            }
        }

        let arena_width: f32 = self.arena_width;
        let arena_height: f32 = self.arena_height;
        for (index, offset) in offsets.into_iter().enumerate() {
            if offset.length_squared() > 0.0 {
                self.monsters[index].translate(offset);
                self.monsters[index].arena_bounds(arena_width, arena_height);
            }
        }
    }

    fn resolve_monster_player_collisions(&mut self) {
        let mut bursts: Vec<(Vec2, ColorRgba, usize, f32)> = Vec::new();
        let mut texts: Vec<(Vec2, String, ColorRgba, f32)> = Vec::new();
        let mut shake: f32 = 0.0;

        for player in self.players.iter_mut() {
            if player.is_downed() || player.is_invulnerable() {
                continue;
            }

            let player_bounds = player.bounds();
            let player_center: Vec2 = player.center();

            for monster in self.monsters.iter() {
                if !monster.is_alive() {
                    continue;
                }

                if player_bounds.intersects(&monster.bounds()) {
                    let knockback_dir: Vec2 = (player_center - monster.center()).normalized();
                    let damage: i32 = monster.kind.contact_damage();
                    if player.take_damage(damage, knockback_dir) {
                        bursts.push((player_center, CRIMSON, 10, 210.0));
                        shake = shake.max(9.0);

                        if player.is_downed() {
                            texts.push((
                                player_center + Vec2::new(0.0, -18.0),
                                format!("{} DOWN!", player.name.to_uppercase()),
                                CRIMSON,
                                1.2,
                            ));
                            self.sound_events.push(SoundEvent::PlayerDown);
                        } else {
                            texts.push((
                                player_center + Vec2::new(0.0, -14.0),
                                format!("-{} HP", damage),
                                CRIMSON,
                                1.0,
                            ));
                            self.sound_events.push(SoundEvent::PlayerHurt);
                        }
                        break;
                    }
                }
            }
        }

        for (pos, color, count, speed) in bursts {
            self.spawn_particle_burst(pos, color, count, speed);
        }
        for (pos, text, color, scale) in texts {
            self.spawn_floating_text(pos, text, color, 1.05, scale);
        }
        if shake > 0.0 {
            self.add_screen_shake(shake);
        }
    }

    fn update_buddy_revive(&mut self, dt: f32) {
        let p1_down: bool = self.players[0].is_downed();
        let p2_down: bool = self.players[1].is_downed();

        if p1_down == p2_down {
            return;
        }

        let (rescuer_idx, downed_idx): (usize, usize) = if p1_down { (1, 0) } else { (0, 1) };
        let can_revive: bool = self.players[rescuer_idx].can_revive(&self.players[downed_idx]);

        if can_revive {
            if self.players[downed_idx].advance_revive(dt) {
                let pos: Vec2 = self.players[downed_idx].center();
                self.spawn_particle_burst(pos, REVIVE_GREEN, 16, 220.0);
                self.spawn_floating_text(
                    pos + Vec2::new(0.0, -22.0),
                    String::from("REVIVED!"),
                    REVIVE_GREEN,
                    1.2,
                    1.2,
                );
                self.sound_events.push(SoundEvent::PlayerRevive);
            }
        } else {
            self.players[downed_idx].decay_revive(dt);
        }
    }

    fn check_wave_and_end_conditions(&mut self) {
        if self.players[0].is_downed() && self.players[1].is_downed() {
            self.phase = GamePhase::GameOver;
            self.sound_events.push(SoundEvent::GameOver);
            return;
        }

        if self.monsters.is_empty() {
            if self.wave >= TOTAL_WAVES {
                self.phase = GamePhase::Victory;
                self.sound_events.push(SoundEvent::Victory);
                let center: Vec2 = Vec2::new(self.arena_width * 0.5, self.arena_height * 0.45);
                self.spawn_particle_burst(center, GOLD, 28, 300.0);
                self.spawn_particle_burst(center, TURQUOISE, 18, 260.0);
                self.spawn_particle_burst(center, ORANGE, 18, 260.0);
            } else {
                let mut texts: Vec<(Vec2, String, ColorRgba)> = Vec::new();
                for player in self.players.iter_mut() {
                    if player.auto_revive_between_waves() {
                        texts.push((
                            player.center() + Vec2::new(0.0, -20.0),
                            String::from("REVIVED!"),
                            REVIVE_GREEN,
                        ));
                    } else if player.health < player.max_health {
                        player.heal(1);
                        texts.push((
                            player.center() + Vec2::new(0.0, -20.0),
                            String::from("+1 HP"),
                            REVIVE_GREEN,
                        ));
                    }
                }
                for (pos, text, color) in texts {
                    self.spawn_floating_text(pos, text, color, 1.15, 1.05);
                }

                self.wave += 1;
                self.phase = GamePhase::WaveBanner;
                self.wave_banner_timer = WAVE_BANNER_DURATION;
                self.sound_events.push(SoundEvent::WaveStart);
            }
        }
    }

    fn update_effects(&mut self, dt: f32) {
        self.particles.retain_mut(|particle| particle.update(dt));
        self.floating_texts.retain_mut(|text| text.update(dt));

        if self.screen_shake > 0.0 {
            self.screen_shake = (self.screen_shake - SCREEN_SHAKE_DECAY * dt).max(0.0);
            if self.screen_shake > 0.05 {
                let angle: f32 = self.rng.range_f32(0.0, PI * 2.0);
                let mag: f32 = self
                    .rng
                    .range_f32(self.screen_shake * 0.4, self.screen_shake);
                self.shake_offset = Vec2::from_angle(angle) * mag;
            } else {
                self.screen_shake = 0.0;
                self.shake_offset = Vec2::zero();
            }
        } else {
            self.shake_offset = Vec2::zero();
        }
    }

    fn add_screen_shake(&mut self, amount: f32) {
        if amount > self.screen_shake {
            self.screen_shake = amount;
        }
    }

    fn spawn_particle_burst(&mut self, origin: Vec2, color: ColorRgba, count: usize, speed: f32) {
        for _ in 0..count {
            let angle: f32 = self.rng.range_f32(0.0, PI * 2.0);
            let mag: f32 = self.rng.range_f32(speed * 0.25, speed);
            let velocity: Vec2 = Vec2::from_angle(angle) * mag;
            let radius: f32 = self.rng.range_f32(2.5, 6.0);
            let lifetime: f32 = self.rng.range_f32(0.24, 0.55);
            self.particles
                .push(Particle::new(origin, velocity, color, radius, lifetime));
        }
    }

    fn spawn_floating_text(
        &mut self,
        position: Vec2,
        text: String,
        color: ColorRgba,
        lifetime: f32,
        scale: f32,
    ) {
        self.floating_texts
            .push(FloatingText::new(position, text, color, lifetime, scale));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hammer::{HAMMER_COOLDOWN, HAMMER_SWING_DURATION};
    use crate::monster::{BOSS_HEALTH, SLIME_SCORE};
    use crate::player::{PLAYER_MAX_HEALTH, PLAYER_MOVEMENT_SPEED, PLAYER_REVIVE_DURATION};

    fn enter_playing_without_monsters(game: &mut GameState) {
        game.set_p2_ai(false);
        game.start_game();
        game.phase = GamePhase::Playing;
        game.wave_banner_timer = 0.0;
        game.monsters.clear();
    }

    #[test]
    fn test_movement_normalization_and_arena_bounds_clamping() {
        let mut player: Player = Player::new(1, "Bro 1", 200.0, 200.0, TURQUOISE);
        let diagonal_input: PlayerInput = PlayerInput {
            up: false,
            down: true,
            left: false,
            right: true,
            swing: false,
            analog_axis: None,
        };

        let start: Vec2 = player.get_location();
        player.apply_movement(diagonal_input, 1.0);
        let moved: f32 = start.distance_to(player.get_location());
        assert!((moved - PLAYER_MOVEMENT_SPEED).abs() < 0.05);

        player.set_location(-50.0, -50.0);
        player.arena_bounds(DEFAULT_ARENA_WIDTH, DEFAULT_ARENA_HEIGHT);
        assert_eq!(
            player.get_location(),
            Vec2::new(WALL_THICKNESS, WALL_THICKNESS)
        );

        player.set_location(DEFAULT_ARENA_WIDTH + 100.0, DEFAULT_ARENA_HEIGHT + 100.0);
        player.arena_bounds(DEFAULT_ARENA_WIDTH, DEFAULT_ARENA_HEIGHT);
        assert_eq!(
            player.get_location(),
            Vec2::new(
                DEFAULT_ARENA_WIDTH - WALL_THICKNESS - PLAYER_DIMENSIONS,
                DEFAULT_ARENA_HEIGHT - WALL_THICKNESS - PLAYER_DIMENSIONS,
            )
        );
    }

    #[test]
    fn test_player_collision_detection_and_resolution() {
        let mut p1: Player = Player::new(1, "Bro 1", 300.0, 300.0, TURQUOISE);
        let mut p2: Player = Player::new(2, "Bro 2", 316.0, 304.0, ORANGE);

        assert!(p1.has_player_collision(&p2));
        let resolved: bool = Player::resolve_player_collision(&mut p1, &mut p2);
        assert!(resolved);
        assert!(!p1.has_player_collision(&p2));
    }

    #[test]
    fn test_directional_hammer_hit_and_single_hit_per_swing() {
        let mut game: GameState = GameState::with_default_arena();
        enter_playing_without_monsters(&mut game);

        game.players[0].set_location(400.0, 300.0);
        game.players[0].facing = Vec2::new(1.0, 0.0);
        game.players[1].set_location(900.0, 500.0);

        // Place a 3-HP Brute directly in front and another Brute directly behind.
        let front_id: u32 = game.spawn_monster_at(MonsterKind::Brute, 456.0, 295.0);
        let behind_id: u32 = game.spawn_monster_at(MonsterKind::Brute, 310.0, 295.0);

        let swing_input: InputState = InputState {
            player1: PlayerInput {
                swing: true,
                ..PlayerInput::default()
            },
            ..InputState::default()
        };

        // Run through the entire swing duration frame-by-frame.
        let step: f32 = 1.0 / 60.0;
        let frames: usize = (HAMMER_SWING_DURATION / step).ceil() as usize + 1;
        for frame in 0..frames {
            let current_input: InputState = if frame == 0 {
                swing_input
            } else {
                InputState::default()
            };
            game.update(step, current_input);
        }

        let front_monster: &Monster = game
            .monsters
            .iter()
            .find(|monster| monster.id == front_id)
            .expect("front brute should still be alive after 1 hit");
        let behind_monster: &Monster = game
            .monsters
            .iter()
            .find(|monster| monster.id == behind_id)
            .expect("behind brute should still be alive");

        assert!((front_monster.health - (MonsterKind::Brute.max_health() - 1.0)).abs() < 0.001);
        assert!((behind_monster.health - MonsterKind::Brute.max_health()).abs() < 0.001);
    }

    #[test]
    fn test_slime_defeat_updates_score_and_combo() {
        let mut game: GameState = GameState::with_default_arena();
        enter_playing_without_monsters(&mut game);

        game.players[0].set_location(400.0, 320.0);
        game.players[0].facing = Vec2::new(1.0, 0.0);
        game.players[1].set_location(950.0, 500.0);

        // Spawn two slimes in front so we also keep the wave alive after defeating the first.
        game.spawn_monster_at(MonsterKind::Slime, 458.0, 322.0);
        game.spawn_monster_at(MonsterKind::Slime, 900.0, 120.0);

        let swing_input: InputState = InputState {
            player1: PlayerInput {
                swing: true,
                ..PlayerInput::default()
            },
            ..InputState::default()
        };

        for frame in 0..15 {
            let input: InputState = if frame == 0 {
                swing_input
            } else {
                InputState::default()
            };
            game.update(1.0 / 60.0, input);
        }

        assert_eq!(game.monsters_remaining(), 1);
        assert_eq!(game.players[0].score, SLIME_SCORE);
        assert_eq!(game.team_score(), SLIME_SCORE);
        assert_eq!(game.players[0].combo, 1);
    }

    #[test]
    fn test_hammer_cooldown_prevents_immediate_reswing() {
        let mut player: Player = Player::new(1, "Bro 1", 300.0, 300.0, TURQUOISE);

        assert!(player.swing_hammer());
        assert!(!player.swing_hammer());

        player.update_timers(HAMMER_SWING_DURATION);
        assert!(!player.hammer.is_swinging());
        assert!(!player.swing_hammer());

        player.update_timers(HAMMER_COOLDOWN);
        assert!(player.swing_hammer());
    }

    #[test]
    fn test_victory_and_replay_reset() {
        let mut game: GameState = GameState::with_default_arena();
        enter_playing_without_monsters(&mut game);

        game.wave = TOTAL_WAVES;
        game.players[0].score = 1200;
        game.players[0].health = 2;
        game.monsters.clear();

        game.update(1.0 / 60.0, InputState::default());
        assert_eq!(game.phase, GamePhase::Victory);

        let restart_input: InputState = InputState {
            restart: true,
            ..InputState::default()
        };
        game.update(1.0 / 60.0, restart_input);

        assert_eq!(game.phase, GamePhase::WaveBanner);
        assert_eq!(game.wave, 1);
        assert_eq!(game.team_score(), 0);
        assert_eq!(game.players[0].health, PLAYER_MAX_HEALTH);
        assert_eq!(game.players[1].health, PLAYER_MAX_HEALTH);
    }

    #[test]
    fn test_buddy_revive_and_game_over() {
        let mut game: GameState = GameState::with_default_arena();
        enter_playing_without_monsters(&mut game);

        // Keep an enemy far away so wave doesn't complete during the test.
        game.spawn_monster_at(MonsterKind::Slime, 1080.0, 620.0);

        game.players[0].set_location(300.0, 300.0);
        game.players[1].set_location(340.0, 300.0);

        // Down Bro 1 only -> should NOT be Game Over.
        game.players[0].health = 0;
        game.update(0.05, InputState::default());
        assert_eq!(game.phase, GamePhase::Playing);
        assert!(game.players[0].revive_progress > 0.0);

        // Keep Bro 2 within 64px for the full revive duration.
        let steps: usize = (PLAYER_REVIVE_DURATION / 0.05).ceil() as usize + 2;
        for _ in 0..steps {
            game.update(0.05, InputState::default());
        }
        assert!(game.players[0].is_alive());
        assert_eq!(game.phase, GamePhase::Playing);

        // Down BOTH bros -> Game Over.
        game.players[0].health = 0;
        game.players[1].health = 0;
        game.update(0.05, InputState::default());
        assert_eq!(game.phase, GamePhase::GameOver);
    }

    #[test]
    fn test_bot_bro_ai_revive_and_human_drop_in() {
        let mut game: GameState = GameState::with_default_arena();
        game.start_game();
        game.phase = GamePhase::Playing;
        game.wave_banner_timer = 0.0;
        game.monsters.clear();
        game.set_p2_ai(true);

        // Keep wave active with a distant slime.
        game.spawn_monster_at(MonsterKind::Slime, 1080.0, 620.0);

        // Down Bro 1 and place Bot Bro 160px away.
        game.players[0].set_location(260.0, 320.0);
        game.players[0].health = 0;
        game.players[1].set_location(420.0, 320.0);

        let initial_distance: f32 = game.players[1]
            .center()
            .distance_to(game.players[0].center());

        for _ in 0..30 {
            game.update(1.0 / 60.0, InputState::default());
        }

        let new_distance: f32 = game.players[1]
            .center()
            .distance_to(game.players[0].center());
        assert!(new_distance < initial_distance);
        assert!(game.p2_ai_enabled);

        // Human presses a P2 key -> Bot Bro automatically disables.
        let human_p2_input: InputState = InputState {
            player2: PlayerInput {
                right: true,
                ..PlayerInput::default()
            },
            ..InputState::default()
        };
        game.update(1.0 / 60.0, human_p2_input);
        assert!(!game.p2_ai_enabled);
    }

    #[test]
    fn test_boss_summon_thresholds() {
        let mut boss: Monster = Monster::new(1, MonsterKind::Boss, 600.0, 360.0);
        assert_eq!(boss.health, BOSS_HEALTH);

        // Drop boss to 10/14 (~71.4%) -> no summons yet.
        boss.apply_hit(4.0, Vec2::new(1.0, 0.0), 0.0);
        assert!(boss.take_pending_summons().is_empty());

        // Drop boss to 9/14 (~64.3% <= 67%) -> first summon tier triggers once.
        boss.apply_hit(1.0, Vec2::new(1.0, 0.0), 0.0);
        let tier_one: Vec<MonsterKind> = boss.take_pending_summons();
        assert!(!tier_one.is_empty());
        assert!(boss.take_pending_summons().is_empty());

        // Drop boss to 4/14 (~28.6% <= 34%) -> second summon tier triggers once.
        boss.apply_hit(5.0, Vec2::new(1.0, 0.0), 0.0);
        let tier_two: Vec<MonsterKind> = boss.take_pending_summons();
        assert!(!tier_two.is_empty());
        assert!(boss.take_pending_summons().is_empty());
    }

    #[test]
    fn test_edge_spawns_keep_safe_distance_from_players() {
        let mut game: GameState = GameState::with_default_arena();
        game.start_game();

        // Advance past wave banner so Wave 1 spawns at arena edges.
        let steps: usize = (WAVE_BANNER_DURATION / 0.05).ceil() as usize + 2;
        for _ in 0..steps {
            game.update(0.05, InputState::default());
        }

        assert_eq!(game.phase, GamePhase::Playing);
        assert_eq!(game.monsters_remaining(), 6);

        for monster in game.monsters.iter() {
            for player in game.players.iter() {
                let dist: f32 = monster.center().distance_to(player.center());
                assert!(
                    dist >= MIN_SPAWN_PLAYER_DISTANCE - 1.0,
                    "monster spawned too close to player: {}px",
                    dist
                );
            }
        }
    }

    #[test]
    fn test_between_wave_heal_and_auto_revive() {
        let mut game: GameState = GameState::with_default_arena();
        enter_playing_without_monsters(&mut game);

        game.wave = 1;
        game.players[0].health = 3;
        game.players[1].health = 0;
        game.monsters.clear();

        game.update(1.0 / 60.0, InputState::default());

        assert_eq!(game.wave, 2);
        assert_eq!(game.phase, GamePhase::WaveBanner);
        assert_eq!(game.players[0].health, 4);
        assert!(game.players[1].is_alive());
    }

    #[test]
    fn test_title_enter_preserves_bot_bro_and_combo_scales_score() {
        let mut game: GameState = GameState::with_default_arena();
        assert!(game.p2_ai_enabled);

        // Pressing Enter on Title sets both start and player2.swing, but must keep Bot Bro enabled.
        let enter_input: InputState = InputState {
            start: true,
            player2: PlayerInput {
                swing: true,
                ..PlayerInput::default()
            },
            ..InputState::default()
        };
        game.update(1.0 / 60.0, enter_input);
        game.update(1.0 / 60.0, enter_input);
        assert_eq!(game.phase, GamePhase::WaveBanner);
        assert!(game.p2_ai_enabled);

        let first_award: u32 = game.players[0].add_smash_score(SLIME_SCORE);
        let second_award: u32 = game.players[0].add_smash_score(SLIME_SCORE);
        assert_eq!(first_award, SLIME_SCORE);
        assert_eq!(second_award, SLIME_SCORE * 2);
        assert_eq!(game.players[0].combo_multiplier(), 2);
    }

    #[test]
    fn test_mobile_mode_forces_and_locks_bot_bro() {
        let mut game: GameState = GameState::with_default_arena();
        enter_playing_without_monsters(&mut game);
        game.spawn_monster_at(MonsterKind::Slime, 1080.0, 620.0);

        assert!(!game.p2_ai_enabled);
        game.set_mobile_mode(true);
        assert!(game.is_mobile_mode());
        assert!(game.p2_ai_enabled);

        // Attempting to toggle or disable Bot Bro while in mobile mode must keep it locked on.
        game.set_p2_ai(false);
        assert!(game.p2_ai_enabled);
        game.toggle_p2_ai();
        assert!(game.p2_ai_enabled);

        // Toggle key and human P2 input must also be ignored in mobile mode.
        let p2_and_toggle: InputState = InputState {
            player2: PlayerInput {
                right: true,
                swing: true,
                ..PlayerInput::default()
            },
            toggle_ai: true,
            ..InputState::default()
        };
        game.update(1.0 / 60.0, p2_and_toggle);
        assert!(game.p2_ai_enabled);

        // Exiting mobile mode restores ability to switch back to 2P Local.
        game.set_mobile_mode(false);
        game.set_p2_ai(false);
        assert!(!game.p2_ai_enabled);
    }

    #[test]
    fn test_analog_stick_movement_and_clamping() {
        let mut player: Player = Player::new(1, "Bro 1", 300.0, 300.0, TURQUOISE);

        // Half tilt moves at half PLAYER_MOVEMENT_SPEED.
        let half_tilt: PlayerInput = PlayerInput {
            analog_axis: Some(Vec2::new(0.5, 0.0)),
            ..PlayerInput::default()
        };
        let start_half: Vec2 = player.get_location();
        player.apply_movement(half_tilt, 1.0);
        let moved_half: f32 = start_half.distance_to(player.get_location());
        assert!((moved_half - PLAYER_MOVEMENT_SPEED * 0.5).abs() < 0.05);

        // Over-unit diagonal analog vector clamps to full PLAYER_MOVEMENT_SPEED.
        let full_diag: PlayerInput = PlayerInput {
            analog_axis: Some(Vec2::new(1.5, 1.5)),
            ..PlayerInput::default()
        };
        let start_full: Vec2 = player.get_location();
        player.apply_movement(full_diag, 1.0);
        let moved_full: f32 = start_full.distance_to(player.get_location());
        assert!((moved_full - PLAYER_MOVEMENT_SPEED).abs() < 0.05);
    }

    #[test]
    fn test_bot_bro_deals_twenty_percent_damage() {
        let mut game: GameState = GameState::with_default_arena();
        enter_playing_without_monsters(&mut game);
        game.set_p2_ai(true);

        game.players[0].set_location(120.0, 120.0);
        game.players[1].set_location(500.0, 320.0);
        game.players[1].facing = Vec2::new(1.0, 0.0);

        let slime_id: u32 = game.spawn_monster_at(MonsterKind::Slime, 558.0, 322.0);
        // Second distant slime keeps the wave active.
        game.spawn_monster_at(MonsterKind::Slime, 1080.0, 620.0);

        // Let Bot Bro complete one full swing against the Slime.
        let step: f32 = 1.0 / 60.0;
        let frames: usize = (HAMMER_SWING_DURATION / step).ceil() as usize + 1;
        for _ in 0..frames {
            game.update(step, InputState::default());
        }

        let slime: &Monster = game
            .monsters
            .iter()
            .find(|monster| monster.id == slime_id)
            .expect("Bot Bro should chip Slime to 80% HP, not one-shot it");
        let expected_hp: f32 =
            MonsterKind::Slime.max_health() - (HAMMER_DAMAGE * BOT_HAMMER_DAMAGE_MULTIPLIER);
        assert!(
            (slime.health - expected_hp).abs() < 0.001,
            "expected {}, got {}",
            expected_hp,
            slime.health
        );
    }

    #[test]
    fn test_ten_wave_progression_and_twin_boss_finale() {
        assert_eq!(TOTAL_WAVES, 10);

        for wave_num in 1..=TOTAL_WAVES {
            let def: WaveDefinition = wave_definition(wave_num);
            let total_foes: usize = def.slimes + def.goblins + def.brutes + def.bosses;
            assert!(total_foes > 0, "wave {} should spawn enemies", wave_num);
        }

        assert_eq!(wave_definition(5).bosses, 1);
        assert_eq!(wave_definition(10).bosses, 2);

        // Clearing Wave 5 advances to Wave 6 instead of ending in Victory.
        let mut game: GameState = GameState::with_default_arena();
        enter_playing_without_monsters(&mut game);
        game.wave = 5;
        game.monsters.clear();
        game.update(1.0 / 60.0, InputState::default());
        assert_eq!(game.wave, 6);
        assert_eq!(game.phase, GamePhase::WaveBanner);

        // Wave 10 spawns Twin Dread Ogres reflected in boss_health_summary().
        game.wave = TOTAL_WAVES;
        game.phase = GamePhase::WaveBanner;
        game.wave_banner_timer = 0.01;
        game.update(0.05, InputState::default());
        let (hp, max_hp, boss_count): (f32, f32, usize) = game
            .boss_health_summary()
            .expect("Wave 10 should spawn Twin Dread Ogres");
        assert_eq!(boss_count, 2);
        assert!((hp - BOSS_HEALTH * 2.0).abs() < 0.001);
        assert!((max_hp - BOSS_HEALTH * 2.0).abs() < 0.001);
    }
}
