use std::f32::consts::PI;
use std::ops::{Add, AddAssign, Mul, Sub, SubAssign};

pub const WALL_THICKNESS: f32 = 32.0;

pub const ARENA_FLOOR_DARK: ColorRgba = ColorRgba::new(0.16, 0.17, 0.21, 1.00);
pub const ARENA_FLOOR_LIGHT: ColorRgba = ColorRgba::new(0.20, 0.21, 0.26, 1.00);
pub const ARENA_WALL_BASE: ColorRgba = ColorRgba::new(0.11, 0.11, 0.15, 1.00);
pub const ARENA_WALL_TRIM: ColorRgba = ColorRgba::new(0.28, 0.29, 0.36, 1.00);

pub const TURQUOISE: ColorRgba = ColorRgba::new(0.00, 1.00, 1.00, 1.00);
pub const ORANGE: ColorRgba = ColorRgba::new(1.00, 0.40, 0.10, 1.00);
pub const GOLD: ColorRgba = ColorRgba::new(1.00, 0.84, 0.22, 1.00);
pub const WHITE: ColorRgba = ColorRgba::new(1.00, 1.00, 1.00, 1.00);
pub const CRIMSON: ColorRgba = ColorRgba::new(0.92, 0.22, 0.28, 1.00);
pub const REVIVE_GREEN: ColorRgba = ColorRgba::new(0.32, 0.96, 0.56, 1.00);

pub const SLIME_COLOR: ColorRgba = ColorRgba::new(0.28, 0.86, 0.40, 1.00);
pub const GOBLIN_COLOR: ColorRgba = ColorRgba::new(0.92, 0.30, 0.48, 1.00);
pub const BRUTE_COLOR: ColorRgba = ColorRgba::new(0.58, 0.34, 0.88, 1.00);
pub const BOSS_COLOR: ColorRgba = ColorRgba::new(0.84, 0.15, 0.22, 1.00);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const fn new(x: f32, y: f32) -> Vec2 {
        Vec2 { x, y }
    }

    pub const fn zero() -> Vec2 {
        Vec2 { x: 0.0, y: 0.0 }
    }

    pub fn from_angle(radians: f32) -> Vec2 {
        Vec2 {
            x: radians.cos(),
            y: radians.sin(),
        }
    }

    pub fn length_squared(&self) -> f32 {
        self.x * self.x + self.y * self.y
    }

    pub fn length(&self) -> f32 {
        self.length_squared().sqrt()
    }

    pub fn normalized(&self) -> Vec2 {
        let len: f32 = self.length();
        if len > 0.0001 {
            Vec2::new(self.x / len, self.y / len)
        } else {
            Vec2::zero()
        }
    }

    pub fn dot(&self, other: Vec2) -> f32 {
        self.x * other.x + self.y * other.y
    }

    pub fn distance_to(&self, other: Vec2) -> f32 {
        let dx: f32 = other.x - self.x;
        let dy: f32 = other.y - self.y;
        (dx * dx + dy * dy).sqrt()
    }

    pub fn angle(&self) -> f32 {
        self.y.atan2(self.x)
    }
}

impl Add for Vec2 {
    type Output = Vec2;

    fn add(self, rhs: Vec2) -> Vec2 {
        Vec2::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, rhs: Vec2) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}

impl Sub for Vec2 {
    type Output = Vec2;

    fn sub(self, rhs: Vec2) -> Vec2 {
        Vec2::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl SubAssign for Vec2 {
    fn sub_assign(&mut self, rhs: Vec2) {
        self.x -= rhs.x;
        self.y -= rhs.y;
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;

    fn mul(self, rhs: f32) -> Vec2 {
        Vec2::new(self.x * rhs, self.y * rhs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Bounds {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Bounds {
        Bounds {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn center(&self) -> Vec2 {
        Vec2::new(self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    pub fn intersects(&self, other: &Bounds) -> bool {
        self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }

    pub fn intersects_circle(&self, center: Vec2, radius: f32) -> bool {
        let closest_x: f32 = clamp(center.x, self.x, self.right());
        let closest_y: f32 = clamp(center.y, self.y, self.bottom());
        let dx: f32 = center.x - closest_x;
        let dy: f32 = center.y - closest_y;
        dx * dx + dy * dy <= radius * radius
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ColorRgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> ColorRgba {
        ColorRgba { r, g, b, a }
    }

    pub fn with_alpha(&self, alpha: f32) -> ColorRgba {
        ColorRgba {
            r: self.r,
            g: self.g,
            b: self.b,
            a: clamp(alpha, 0.0, 1.0),
        }
    }

    pub fn to_css_rgba(&self) -> String {
        fn channel_to_byte(channel: f32) -> u8 {
            (clamp(channel, 0.0, 1.0) * 255.0).round() as u8
        }

        let red: u8 = channel_to_byte(self.r);
        let green: u8 = channel_to_byte(self.g);
        let blue: u8 = channel_to_byte(self.b);
        let alpha: f32 = clamp(self.a, 0.0, 1.0);
        format!("rgba({}, {}, {}, {:.3})", red, green, blue, alpha)
    }
}

pub fn clamp(value: f32, min: f32, max: f32) -> f32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

pub fn lerp(start: f32, end: f32, t: f32) -> f32 {
    start + (end - start) * t
}

pub fn normalize_angle(mut radians: f32) -> f32 {
    let two_pi: f32 = PI * 2.0;
    while radians > PI {
        radians -= two_pi;
    }
    while radians < -PI {
        radians += two_pi;
    }
    radians
}

pub fn angle_difference(from: f32, to: f32) -> f32 {
    normalize_angle(to - from)
}
