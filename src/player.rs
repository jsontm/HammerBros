use crate::geometry::{clamp, Bounds, ColorRgba, Vec2, WALL_THICKNESS};
use crate::hammer::Hammer;
use crate::input::PlayerInput;

pub const PLAYER_DIMENSIONS: f32 = 34.0;
pub const PLAYER_MOVEMENT_SPEED: f32 = 300.0;
pub const PLAYER_MAX_HEALTH: i32 = 5;
pub const PLAYER_INVULNERABLE_DURATION: f32 = 1.15;
pub const PLAYER_REVIVE_DURATION: f32 = 1.4;
pub const PLAYER_REVIVE_RADIUS: f32 = 64.0;
pub const PLAYER_COMBO_WINDOW: f32 = 2.6;
pub const PLAYER_MAX_COMBO_MULTIPLIER: u32 = 4;

const PLAYER_STEP_DISTANCE: f32 = 5.0;
const PLAYER_HIT_FLASH_DURATION: f32 = 0.22;
const PLAYER_KNOCKBACK_SPEED: f32 = 280.0;
const PLAYER_KNOCKBACK_DRAG: f32 = 9.0;
const PLAYER_REVIVE_HEALTH: i32 = 3;
const PLAYER_BETWEEN_WAVE_REVIVE_HEALTH: i32 = 2;
const PLAYER_REVIVE_DECAY_RATE: f32 = 0.6;
const PLAYER_COLLISION_EPSILON: f32 = 0.01;

#[derive(Debug, Clone)]
pub struct Player {
    pub id: u8,
    pub name: &'static str,
    pub color: ColorRgba,
    location: Vec2,
    width: f32,
    height: f32,
    pub facing: Vec2,
    pub health: i32,
    pub max_health: i32,
    pub score: u32,
    pub combo: u32,
    pub combo_timer: f32,
    pub invulnerable_timer: f32,
    pub hit_flash_timer: f32,
    pub revive_progress: f32,
    pub knockback_velocity: Vec2,
    pub walk_cycle: f32,
    pub hammer: Hammer,
}

impl Player {
    pub fn new(id: u8, name: &'static str, x: f32, y: f32, color: ColorRgba) -> Player {
        let initial_facing: Vec2 = if id == 1 {
            Vec2::new(1.0, 0.0)
        } else {
            Vec2::new(-1.0, 0.0)
        };

        Player {
            id,
            name,
            color,
            location: Vec2::new(x, y),
            width: PLAYER_DIMENSIONS,
            height: PLAYER_DIMENSIONS,
            facing: initial_facing,
            health: PLAYER_MAX_HEALTH,
            max_health: PLAYER_MAX_HEALTH,
            score: 0,
            combo: 0,
            combo_timer: 0.0,
            invulnerable_timer: 0.0,
            hit_flash_timer: 0.0,
            revive_progress: 0.0,
            knockback_velocity: Vec2::zero(),
            walk_cycle: 0.0,
            hammer: Hammer::new(initial_facing.angle()),
        }
    }

    pub fn get_location(&self) -> Vec2 {
        self.location
    }

    pub fn set_location(&mut self, x: f32, y: f32) {
        self.location = Vec2::new(x, y);
    }

    pub fn get_dimensions(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    pub fn bounds(&self) -> Bounds {
        Bounds::new(self.location.x, self.location.y, self.width, self.height)
    }

    pub fn center(&self) -> Vec2 {
        self.bounds().center()
    }

    pub fn is_alive(&self) -> bool {
        self.health > 0
    }

    pub fn is_downed(&self) -> bool {
        self.health <= 0
    }

    pub fn is_invulnerable(&self) -> bool {
        self.invulnerable_timer > 0.0
    }

    pub fn arena_bounds(&mut self, arena_width: f32, arena_height: f32) {
        let min_x: f32 = WALL_THICKNESS;
        let min_y: f32 = WALL_THICKNESS;
        let max_x: f32 = (arena_width - WALL_THICKNESS - self.width).max(min_x);
        let max_y: f32 = (arena_height - WALL_THICKNESS - self.height).max(min_y);

        if self.location.y > max_y {
            self.location.y = max_y;
        }
        if self.location.y < min_y {
            self.location.y = min_y;
        }
        if self.location.x > max_x {
            self.location.x = max_x;
        }
        if self.location.x < min_x {
            self.location.x = min_x;
        }
    }

    pub fn up(&mut self) {
        self.location.y -= PLAYER_STEP_DISTANCE;
        self.facing = Vec2::new(0.0, -1.0);
    }

    pub fn down(&mut self) {
        self.location.y += PLAYER_STEP_DISTANCE;
        self.facing = Vec2::new(0.0, 1.0);
    }

    pub fn left(&mut self) {
        self.location.x -= PLAYER_STEP_DISTANCE;
        self.facing = Vec2::new(-1.0, 0.0);
    }

    pub fn right(&mut self) {
        self.location.x += PLAYER_STEP_DISTANCE;
        self.facing = Vec2::new(1.0, 0.0);
    }

    pub fn apply_movement(&mut self, input: PlayerInput, dt: f32) {
        if self.is_downed() {
            return;
        }

        let axis: Vec2 = input.movement_axis();
        let length: f32 = axis.length();
        if length > 0.0001 {
            let direction: Vec2 = Vec2::new(axis.x / length, axis.y / length);
            let speed_scale: f32 = length.min(1.0);
            self.facing = direction;
            self.location += direction * (PLAYER_MOVEMENT_SPEED * speed_scale * dt);
            self.walk_cycle += dt * 10.0 * speed_scale;
        }
    }

    pub fn has_player_collision(&self, player: &Player) -> bool {
        let player_location: Vec2 = player.get_location();
        let (player_width, player_height): (f32, f32) = player.get_dimensions();
        self.location.x < player_location.x + player_width
            && self.location.x + self.width > player_location.x
            && self.location.y < player_location.y + player_height
            && self.location.y + self.height > player_location.y
    }

    pub fn resolve_player_collision(player1: &mut Player, player2: &mut Player) -> bool {
        if !player1.has_player_collision(player2) {
            return false;
        }

        let center1: Vec2 = player1.center();
        let center2: Vec2 = player2.center();
        let dx: f32 = center2.x - center1.x;
        let dy: f32 = center2.y - center1.y;
        let combined_half_w: f32 = (player1.width + player2.width) * 0.5;
        let combined_half_h: f32 = (player1.height + player2.height) * 0.5;
        let overlap_x: f32 = combined_half_w - dx.abs();
        let overlap_y: f32 = combined_half_h - dy.abs();

        let separation: Vec2 = if overlap_x <= overlap_y {
            let sign: f32 = if dx >= 0.0 { 1.0 } else { -1.0 };
            Vec2::new(sign * (overlap_x + PLAYER_COLLISION_EPSILON), 0.0)
        } else {
            let sign: f32 = if dy >= 0.0 { 1.0 } else { -1.0 };
            Vec2::new(0.0, sign * (overlap_y + PLAYER_COLLISION_EPSILON))
        };

        if player1.is_downed() && player2.is_alive() {
            player2.location += separation;
        } else if player2.is_downed() && player1.is_alive() {
            player1.location -= separation;
        } else {
            player1.location -= separation * 0.5;
            player2.location += separation * 0.5;
        }

        true
    }

    pub fn swing_hammer(&mut self) -> bool {
        if self.is_downed() {
            return false;
        }

        let facing_angle: f32 = self.facing.angle();
        self.hammer.start_swing(facing_angle)
    }

    pub fn take_damage(&mut self, amount: i32, knockback_dir: Vec2) -> bool {
        if self.is_downed() || self.is_invulnerable() || amount <= 0 {
            return false;
        }

        self.health = (self.health - amount).max(0);
        self.invulnerable_timer = PLAYER_INVULNERABLE_DURATION;
        self.hit_flash_timer = PLAYER_HIT_FLASH_DURATION;
        self.combo = 0;
        self.combo_timer = 0.0;

        if self.health > 0 {
            let dir: Vec2 = knockback_dir.normalized();
            self.knockback_velocity = dir * PLAYER_KNOCKBACK_SPEED;
        } else {
            self.knockback_velocity = Vec2::zero();
            self.revive_progress = 0.0;
            self.hammer.reset(self.facing.angle());
        }

        true
    }

    pub fn combo_multiplier(&self) -> u32 {
        let multiplier: u32 = match self.combo {
            0 | 1 => 1,
            2 | 3 => 2,
            4 | 5 => 3,
            _ => PLAYER_MAX_COMBO_MULTIPLIER,
        };
        multiplier
    }

    pub fn add_smash_score(&mut self, base_points: u32) -> u32 {
        self.combo += 1;
        self.combo_timer = PLAYER_COMBO_WINDOW;
        let multiplier: u32 = self.combo_multiplier();
        let awarded: u32 = base_points * multiplier;
        self.score += awarded;
        awarded
    }

    pub fn heal(&mut self, amount: i32) {
        if self.is_alive() && amount > 0 {
            self.health = (self.health + amount).min(self.max_health);
        }
    }

    pub fn revive_ratio(&self) -> f32 {
        clamp(self.revive_progress / PLAYER_REVIVE_DURATION, 0.0, 1.0)
    }

    pub fn can_revive(&self, downed_buddy: &Player) -> bool {
        if self.is_downed() || downed_buddy.is_alive() {
            return false;
        }

        self.center().distance_to(downed_buddy.center()) <= PLAYER_REVIVE_RADIUS
    }

    pub fn advance_revive(&mut self, dt: f32) -> bool {
        if self.is_alive() {
            return false;
        }

        self.revive_progress += dt;
        if self.revive_progress >= PLAYER_REVIVE_DURATION {
            self.health = PLAYER_REVIVE_HEALTH.min(self.max_health);
            self.revive_progress = 0.0;
            self.invulnerable_timer = PLAYER_INVULNERABLE_DURATION;
            self.hit_flash_timer = 0.0;
            return true;
        }

        false
    }

    pub fn decay_revive(&mut self, dt: f32) {
        if self.is_downed() && self.revive_progress > 0.0 {
            self.revive_progress = (self.revive_progress - dt * PLAYER_REVIVE_DECAY_RATE).max(0.0);
        }
    }

    pub fn auto_revive_between_waves(&mut self) -> bool {
        if self.is_downed() {
            self.health = PLAYER_BETWEEN_WAVE_REVIVE_HEALTH.min(self.max_health);
            self.revive_progress = 0.0;
            self.invulnerable_timer = PLAYER_INVULNERABLE_DURATION;
            return true;
        }

        false
    }

    pub fn update_timers(&mut self, dt: f32) {
        self.hammer.update(dt);

        if self.invulnerable_timer > 0.0 {
            self.invulnerable_timer = (self.invulnerable_timer - dt).max(0.0);
        }

        if self.hit_flash_timer > 0.0 {
            self.hit_flash_timer = (self.hit_flash_timer - dt).max(0.0);
        }

        if self.combo_timer > 0.0 {
            self.combo_timer = (self.combo_timer - dt).max(0.0);
            if self.combo_timer <= 0.0 {
                self.combo = 0;
            }
        }

        if self.knockback_velocity.length_squared() > 1.0 {
            self.location += self.knockback_velocity * dt;
            let damping: f32 = (1.0 - PLAYER_KNOCKBACK_DRAG * dt).max(0.0);
            self.knockback_velocity = self.knockback_velocity * damping;
        } else {
            self.knockback_velocity = Vec2::zero();
        }
    }

    pub fn reset(&mut self, x: f32, y: f32) {
        let initial_facing: Vec2 = if self.id == 1 {
            Vec2::new(1.0, 0.0)
        } else {
            Vec2::new(-1.0, 0.0)
        };

        self.location = Vec2::new(x, y);
        self.facing = initial_facing;
        self.health = self.max_health;
        self.score = 0;
        self.combo = 0;
        self.combo_timer = 0.0;
        self.invulnerable_timer = 0.0;
        self.hit_flash_timer = 0.0;
        self.revive_progress = 0.0;
        self.knockback_velocity = Vec2::zero();
        self.walk_cycle = 0.0;
        self.hammer.reset(initial_facing.angle());
    }
}
