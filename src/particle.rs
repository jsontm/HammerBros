use crate::geometry::{clamp, ColorRgba, Vec2};

const PARTICLE_DRAG: f32 = 4.2;
const FLOATING_TEXT_RISE_SPEED: f32 = 46.0;

#[derive(Debug, Clone)]
pub struct Particle {
    pub position: Vec2,
    pub velocity: Vec2,
    pub color: ColorRgba,
    pub radius: f32,
    pub lifetime: f32,
    pub max_lifetime: f32,
}

impl Particle {
    pub fn new(
        position: Vec2,
        velocity: Vec2,
        color: ColorRgba,
        radius: f32,
        lifetime: f32,
    ) -> Particle {
        Particle {
            position,
            velocity,
            color,
            radius,
            lifetime,
            max_lifetime: lifetime.max(0.01),
        }
    }

    pub fn update(&mut self, dt: f32) -> bool {
        self.lifetime -= dt;
        if self.lifetime <= 0.0 {
            return false;
        }

        self.position += self.velocity * dt;
        let damping: f32 = (1.0 - PARTICLE_DRAG * dt).max(0.0);
        self.velocity = self.velocity * damping;
        true
    }

    pub fn alpha(&self) -> f32 {
        clamp(self.lifetime / self.max_lifetime, 0.0, 1.0)
    }
}

#[derive(Debug, Clone)]
pub struct FloatingText {
    pub position: Vec2,
    pub text: String,
    pub color: ColorRgba,
    pub lifetime: f32,
    pub max_lifetime: f32,
    pub scale: f32,
}

impl FloatingText {
    pub fn new(
        position: Vec2,
        text: String,
        color: ColorRgba,
        lifetime: f32,
        scale: f32,
    ) -> FloatingText {
        FloatingText {
            position,
            text,
            color,
            lifetime,
            max_lifetime: lifetime.max(0.01),
            scale,
        }
    }

    pub fn update(&mut self, dt: f32) -> bool {
        self.lifetime -= dt;
        if self.lifetime <= 0.0 {
            return false;
        }

        self.position.y -= FLOATING_TEXT_RISE_SPEED * dt;
        true
    }

    pub fn alpha(&self) -> f32 {
        clamp(self.lifetime / self.max_lifetime, 0.0, 1.0)
    }
}
