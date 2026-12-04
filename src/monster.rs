use crate::geometry::{
    clamp, Bounds, ColorRgba, Vec2, BOSS_COLOR, BRUTE_COLOR, GOBLIN_COLOR, SLIME_COLOR,
    WALL_THICKNESS,
};

pub const SLIME_SIZE: f32 = 30.0;
pub const SLIME_SPEED: f32 = 105.0;
pub const SLIME_HEALTH: f32 = 1.0;
pub const SLIME_SCORE: u32 = 100;
pub const SLIME_KNOCKBACK_MULT: f32 = 1.0;

pub const GOBLIN_SIZE: f32 = 28.0;
pub const GOBLIN_SPEED: f32 = 165.0;
pub const GOBLIN_HEALTH: f32 = 2.0;
pub const GOBLIN_SCORE: u32 = 175;
pub const GOBLIN_KNOCKBACK_MULT: f32 = 1.15;

pub const BRUTE_SIZE: f32 = 44.0;
pub const BRUTE_SPEED: f32 = 88.0;
pub const BRUTE_HEALTH: f32 = 3.0;
pub const BRUTE_SCORE: u32 = 300;
pub const BRUTE_KNOCKBACK_MULT: f32 = 0.55;

pub const BOSS_SIZE: f32 = 68.0;
pub const BOSS_SPEED: f32 = 112.0;
pub const BOSS_HEALTH: f32 = 14.0;
pub const BOSS_SCORE: u32 = 1500;
pub const BOSS_CONTACT_DAMAGE: i32 = 2;
pub const BOSS_KNOCKBACK_MULT: f32 = 0.30;

pub const BOSS_SUMMON_THRESHOLD_ONE: f32 = 0.67;
pub const BOSS_SUMMON_THRESHOLD_TWO: f32 = 0.34;
pub const BOSS_CHARGE_COOLDOWN: f32 = 3.2;
pub const BOSS_WINDUP_DURATION: f32 = 0.65;
pub const BOSS_CHARGE_DURATION: f32 = 0.55;
pub const BOSS_CHARGE_SPEED: f32 = 390.0;
const BOSS_CHARGE_MIN_DISTANCE: f32 = 85.0;
const BOSS_CHARGE_MAX_DISTANCE: f32 = 580.0;

const MONSTER_HIT_FLASH_DURATION: f32 = 0.16;
const MONSTER_KNOCKBACK_DRAG: f32 = 7.5;
const MONSTER_ALIVE_EPSILON: f32 = 0.001;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonsterKind {
    Slime,
    Goblin,
    Brute,
    Boss,
}

impl MonsterKind {
    pub fn size(&self) -> f32 {
        match self {
            MonsterKind::Slime => SLIME_SIZE,
            MonsterKind::Goblin => GOBLIN_SIZE,
            MonsterKind::Brute => BRUTE_SIZE,
            MonsterKind::Boss => BOSS_SIZE,
        }
    }

    pub fn speed(&self) -> f32 {
        match self {
            MonsterKind::Slime => SLIME_SPEED,
            MonsterKind::Goblin => GOBLIN_SPEED,
            MonsterKind::Brute => BRUTE_SPEED,
            MonsterKind::Boss => BOSS_SPEED,
        }
    }

    pub fn max_health(&self) -> f32 {
        match self {
            MonsterKind::Slime => SLIME_HEALTH,
            MonsterKind::Goblin => GOBLIN_HEALTH,
            MonsterKind::Brute => BRUTE_HEALTH,
            MonsterKind::Boss => BOSS_HEALTH,
        }
    }

    pub fn score_value(&self) -> u32 {
        match self {
            MonsterKind::Slime => SLIME_SCORE,
            MonsterKind::Goblin => GOBLIN_SCORE,
            MonsterKind::Brute => BRUTE_SCORE,
            MonsterKind::Boss => BOSS_SCORE,
        }
    }

    pub fn contact_damage(&self) -> i32 {
        match self {
            MonsterKind::Boss => BOSS_CONTACT_DAMAGE,
            _ => 1,
        }
    }

    pub fn knockback_multiplier(&self) -> f32 {
        match self {
            MonsterKind::Slime => SLIME_KNOCKBACK_MULT,
            MonsterKind::Goblin => GOBLIN_KNOCKBACK_MULT,
            MonsterKind::Brute => BRUTE_KNOCKBACK_MULT,
            MonsterKind::Boss => BOSS_KNOCKBACK_MULT,
        }
    }

    pub fn color(&self) -> ColorRgba {
        match self {
            MonsterKind::Slime => SLIME_COLOR,
            MonsterKind::Goblin => GOBLIN_COLOR,
            MonsterKind::Brute => BRUTE_COLOR,
            MonsterKind::Boss => BOSS_COLOR,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            MonsterKind::Slime => "Slime",
            MonsterKind::Goblin => "Goblin",
            MonsterKind::Brute => "Brute",
            MonsterKind::Boss => "Dread Ogre",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BossChargeState {
    Idle,
    Windup { remaining: f32, target_dir: Vec2 },
    Charging { remaining: f32, dir: Vec2 },
}

#[derive(Debug, Clone)]
pub struct Monster {
    pub id: u32,
    pub kind: MonsterKind,
    location: Vec2,
    pub width: f32,
    pub height: f32,
    pub health: f32,
    pub max_health: f32,
    pub facing: Vec2,
    pub knockback_velocity: Vec2,
    pub hit_flash_timer: f32,
    pub anim_time: f32,
    pub charge_state: BossChargeState,
    pub charge_cooldown: f32,
    summoned_tier_one: bool,
    summoned_tier_two: bool,
}

impl Monster {
    pub fn new(id: u32, kind: MonsterKind, x: f32, y: f32) -> Monster {
        let size: f32 = kind.size();
        let max_health: f32 = kind.max_health();

        Monster {
            id,
            kind,
            location: Vec2::new(x, y),
            width: size,
            height: size,
            health: max_health,
            max_health,
            facing: Vec2::new(-1.0, 0.0),
            knockback_velocity: Vec2::zero(),
            hit_flash_timer: 0.0,
            anim_time: 0.0,
            charge_state: BossChargeState::Idle,
            charge_cooldown: BOSS_CHARGE_COOLDOWN * 0.75,
            summoned_tier_one: false,
            summoned_tier_two: false,
        }
    }

    pub fn get_location(&self) -> Vec2 {
        self.location
    }

    pub fn set_location(&mut self, x: f32, y: f32) {
        self.location = Vec2::new(x, y);
    }

    pub fn translate(&mut self, delta: Vec2) {
        self.location += delta;
    }

    pub fn bounds(&self) -> Bounds {
        Bounds::new(self.location.x, self.location.y, self.width, self.height)
    }

    pub fn center(&self) -> Vec2 {
        self.bounds().center()
    }

    pub fn radius(&self) -> f32 {
        self.width * 0.5
    }

    pub fn is_alive(&self) -> bool {
        self.health > MONSTER_ALIVE_EPSILON
    }

    pub fn health_ratio(&self) -> f32 {
        if self.max_health <= 0.0 {
            0.0
        } else {
            clamp(self.health / self.max_health, 0.0, 1.0)
        }
    }

    pub fn apply_hit(&mut self, damage: f32, knockback_dir: Vec2, knockback_force: f32) -> bool {
        if !self.is_alive() || damage <= 0.0 {
            return false;
        }

        self.health = (self.health - damage).max(0.0);
        if self.health <= MONSTER_ALIVE_EPSILON {
            self.health = 0.0;
        }
        self.hit_flash_timer = MONSTER_HIT_FLASH_DURATION;

        let dir: Vec2 = knockback_dir.normalized();
        let impulse: f32 = knockback_force * self.kind.knockback_multiplier();
        self.knockback_velocity = dir * impulse;

        !self.is_alive()
    }

    pub fn take_pending_summons(&mut self) -> Vec<MonsterKind> {
        if self.kind != MonsterKind::Boss || !self.is_alive() {
            return Vec::new();
        }

        let ratio: f32 = self.health_ratio();
        let mut summons: Vec<MonsterKind> = Vec::new();

        if !self.summoned_tier_one && ratio <= BOSS_SUMMON_THRESHOLD_ONE {
            self.summoned_tier_one = true;
            summons.push(MonsterKind::Slime);
            summons.push(MonsterKind::Slime);
            summons.push(MonsterKind::Goblin);
        }

        if !self.summoned_tier_two && ratio <= BOSS_SUMMON_THRESHOLD_TWO {
            self.summoned_tier_two = true;
            summons.push(MonsterKind::Goblin);
            summons.push(MonsterKind::Goblin);
            summons.push(MonsterKind::Brute);
        }

        summons
    }

    pub fn update(
        &mut self,
        dt: f32,
        target_center: Option<Vec2>,
        arena_width: f32,
        arena_height: f32,
    ) -> bool {
        self.anim_time += dt;

        if self.hit_flash_timer > 0.0 {
            self.hit_flash_timer = (self.hit_flash_timer - dt).max(0.0);
        }

        let mut started_charge: bool = false;

        if self.kind == MonsterKind::Boss {
            started_charge = self.update_boss_movement(dt, target_center);
        } else if let Some(target) = target_center {
            let to_target: Vec2 = target - self.center();
            if to_target.length_squared() > 1.0 {
                let dir: Vec2 = to_target.normalized();
                self.facing = dir;
                self.location += dir * (self.kind.speed() * dt);
            }
        }

        if self.knockback_velocity.length_squared() > 1.0 {
            self.location += self.knockback_velocity * dt;
            let damping: f32 = (1.0 - MONSTER_KNOCKBACK_DRAG * dt).max(0.0);
            self.knockback_velocity = self.knockback_velocity * damping;
        } else {
            self.knockback_velocity = Vec2::zero();
        }

        let hit_wall: bool = self.arena_bounds(arena_width, arena_height);
        if hit_wall {
            if let BossChargeState::Charging { .. } = self.charge_state {
                self.charge_state = BossChargeState::Idle;
                self.charge_cooldown = BOSS_CHARGE_COOLDOWN;
            }
        }

        started_charge
    }

    fn update_boss_movement(&mut self, dt: f32, target_center: Option<Vec2>) -> bool {
        let mut started_charge: bool = false;

        match self.charge_state {
            BossChargeState::Idle => {
                if self.charge_cooldown > 0.0 {
                    self.charge_cooldown = (self.charge_cooldown - dt).max(0.0);
                }

                if let Some(target) = target_center {
                    let to_target: Vec2 = target - self.center();
                    let distance: f32 = to_target.length();
                    if distance > 1.0 {
                        let dir: Vec2 = to_target.normalized();
                        self.facing = dir;

                        if self.charge_cooldown <= 0.0
                            && distance >= BOSS_CHARGE_MIN_DISTANCE
                            && distance <= BOSS_CHARGE_MAX_DISTANCE
                        {
                            self.charge_state = BossChargeState::Windup {
                                remaining: BOSS_WINDUP_DURATION,
                                target_dir: dir,
                            };
                        } else {
                            self.location += dir * (self.kind.speed() * dt);
                        }
                    }
                }
            }
            BossChargeState::Windup {
                remaining,
                target_dir,
            } => {
                let updated_dir: Vec2 = if let Some(target) = target_center {
                    let to_target: Vec2 = target - self.center();
                    if to_target.length_squared() > 1.0 {
                        to_target.normalized()
                    } else {
                        target_dir
                    }
                } else {
                    target_dir
                };
                self.facing = updated_dir;

                let next_remaining: f32 = remaining - dt;
                if next_remaining <= 0.0 {
                    self.charge_state = BossChargeState::Charging {
                        remaining: BOSS_CHARGE_DURATION,
                        dir: updated_dir,
                    };
                    started_charge = true;
                } else {
                    self.charge_state = BossChargeState::Windup {
                        remaining: next_remaining,
                        target_dir: updated_dir,
                    };
                }
            }
            BossChargeState::Charging { remaining, dir } => {
                self.facing = dir;
                self.location += dir * (BOSS_CHARGE_SPEED * dt);

                let next_remaining: f32 = remaining - dt;
                if next_remaining <= 0.0 {
                    self.charge_state = BossChargeState::Idle;
                    self.charge_cooldown = BOSS_CHARGE_COOLDOWN;
                } else {
                    self.charge_state = BossChargeState::Charging {
                        remaining: next_remaining,
                        dir,
                    };
                }
            }
        }

        started_charge
    }

    pub fn arena_bounds(&mut self, arena_width: f32, arena_height: f32) -> bool {
        let min_x: f32 = WALL_THICKNESS;
        let min_y: f32 = WALL_THICKNESS;
        let max_x: f32 = (arena_width - WALL_THICKNESS - self.width).max(min_x);
        let max_y: f32 = (arena_height - WALL_THICKNESS - self.height).max(min_y);
        let mut clamped: bool = false;

        if self.location.x < min_x {
            self.location.x = min_x;
            clamped = true;
        } else if self.location.x > max_x {
            self.location.x = max_x;
            clamped = true;
        }

        if self.location.y < min_y {
            self.location.y = min_y;
            clamped = true;
        } else if self.location.y > max_y {
            self.location.y = max_y;
            clamped = true;
        }

        clamped
    }
}
