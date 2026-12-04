use std::f32::consts::PI;

use crate::geometry::{clamp, lerp, Bounds, Vec2};

pub const HAMMER_REACH: f32 = 66.0;
pub const HAMMER_HEAD_RADIUS: f32 = 18.0;
pub const HAMMER_ARC_RADIANS: f32 = PI * 0.72;
pub const HAMMER_SWING_DURATION: f32 = 0.22;
pub const HAMMER_COOLDOWN: f32 = 0.32;
pub const HAMMER_DAMAGE: f32 = 1.0;
pub const HAMMER_KNOCKBACK: f32 = 460.0;

const SWEEP_ANGLE_STEP: f32 = 0.08;
const INNER_SHAFT_REACH_RATIO: f32 = 0.58;
const INNER_SHAFT_RADIUS_RATIO: f32 = 0.85;

#[derive(Debug, Clone)]
pub struct Hammer {
    swing_elapsed: f32,
    swinging: bool,
    cooldown_remaining: f32,
    facing_angle: f32,
    swing_direction: f32,
    previous_angle: f32,
    hit_monster_ids: Vec<u32>,
}

impl Hammer {
    pub fn new(initial_facing_angle: f32) -> Hammer {
        Hammer {
            swing_elapsed: 0.0,
            swinging: false,
            cooldown_remaining: 0.0,
            facing_angle: initial_facing_angle,
            swing_direction: 1.0,
            previous_angle: initial_facing_angle,
            hit_monster_ids: Vec::new(),
        }
    }

    pub fn can_swing(&self) -> bool {
        !self.swinging && self.cooldown_remaining <= 0.0
    }

    pub fn is_swinging(&self) -> bool {
        self.swinging
    }

    pub fn cooldown_remaining(&self) -> f32 {
        self.cooldown_remaining
    }

    pub fn facing_angle(&self) -> f32 {
        self.facing_angle
    }

    pub fn swing_direction(&self) -> f32 {
        self.swing_direction
    }

    pub fn swing_progress(&self) -> f32 {
        if !self.swinging {
            0.0
        } else {
            clamp(self.swing_elapsed / HAMMER_SWING_DURATION, 0.0, 1.0)
        }
    }

    pub fn start_angle(&self) -> f32 {
        self.facing_angle - self.swing_direction * (HAMMER_ARC_RADIANS * 0.5)
    }

    pub fn end_angle(&self) -> f32 {
        self.facing_angle + self.swing_direction * (HAMMER_ARC_RADIANS * 0.5)
    }

    pub fn current_angle(&self) -> f32 {
        fn ease_out_cubic(t: f32) -> f32 {
            let inverse: f32 = 1.0 - clamp(t, 0.0, 1.0);
            1.0 - inverse * inverse * inverse
        }

        if !self.swinging {
            return self.facing_angle;
        }

        let eased: f32 = ease_out_cubic(self.swing_progress());
        lerp(self.start_angle(), self.end_angle(), eased)
    }

    pub fn previous_angle(&self) -> f32 {
        if !self.swinging {
            self.facing_angle
        } else {
            self.previous_angle
        }
    }

    pub fn head_position(&self, origin: Vec2) -> Vec2 {
        let angle: f32 = self.current_angle();
        origin + Vec2::from_angle(angle) * HAMMER_REACH
    }

    pub fn start_swing(&mut self, facing_angle: f32) -> bool {
        if !self.can_swing() {
            return false;
        }

        self.facing_angle = facing_angle;
        self.swing_direction = -self.swing_direction;
        self.swinging = true;
        self.swing_elapsed = 0.0;
        self.cooldown_remaining = HAMMER_COOLDOWN;
        self.previous_angle = self.start_angle();
        self.hit_monster_ids.clear();
        true
    }

    pub fn update(&mut self, dt: f32) {
        if self.cooldown_remaining > 0.0 {
            self.cooldown_remaining = (self.cooldown_remaining - dt).max(0.0);
        }

        if self.swinging {
            self.previous_angle = self.current_angle();
            self.swing_elapsed += dt;
            if self.swing_elapsed >= HAMMER_SWING_DURATION {
                self.swinging = false;
                self.swing_elapsed = 0.0;
                self.hit_monster_ids.clear();
            }
        }
    }

    pub fn has_hit(&self, monster_id: u32) -> bool {
        self.hit_monster_ids.contains(&monster_id)
    }

    pub fn mark_hit(&mut self, monster_id: u32) {
        if !self.has_hit(monster_id) {
            self.hit_monster_ids.push(monster_id);
        }
    }

    pub fn hits_target(&self, origin: Vec2, target_bounds: Bounds) -> bool {
        fn check_angle(origin: Vec2, angle: f32, target_bounds: Bounds) -> bool {
            let dir: Vec2 = Vec2::from_angle(angle);
            let head_center: Vec2 = origin + dir * HAMMER_REACH;
            if target_bounds.intersects_circle(head_center, HAMMER_HEAD_RADIUS) {
                return true;
            }

            let inner_center: Vec2 = origin + dir * (HAMMER_REACH * INNER_SHAFT_REACH_RATIO);
            let inner_radius: f32 = HAMMER_HEAD_RADIUS * INNER_SHAFT_RADIUS_RATIO;
            target_bounds.intersects_circle(inner_center, inner_radius)
        }

        if !self.swinging {
            return false;
        }

        let start: f32 = self.previous_angle;
        let end: f32 = self.current_angle();
        let sweep_delta: f32 = (end - start).abs();
        let steps: usize = ((sweep_delta / SWEEP_ANGLE_STEP).ceil() as usize).max(1);

        for step_index in 0..=steps {
            let t: f32 = step_index as f32 / steps as f32;
            let sample_angle: f32 = lerp(start, end, t);
            if check_angle(origin, sample_angle, target_bounds) {
                return true;
            }
        }

        false
    }

    pub fn reset(&mut self, facing_angle: f32) {
        self.swing_elapsed = 0.0;
        self.swinging = false;
        self.cooldown_remaining = 0.0;
        self.facing_angle = facing_angle;
        self.previous_angle = facing_angle;
        self.hit_monster_ids.clear();
    }
}
