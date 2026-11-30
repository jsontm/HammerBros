use crate::geometry::Vec2;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PlayerInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub swing: bool,
}

impl PlayerInput {
    pub fn has_any_input(&self) -> bool {
        self.up || self.down || self.left || self.right || self.swing
    }

    pub fn movement_axis(&self) -> Vec2 {
        let mut dx: f32 = 0.0;
        let mut dy: f32 = 0.0;

        if self.left {
            dx -= 1.0;
        }
        if self.right {
            dx += 1.0;
        }
        if self.up {
            dy -= 1.0;
        }
        if self.down {
            dy += 1.0;
        }

        Vec2::new(dx, dy)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct InputState {
    pub player1: PlayerInput,
    pub player2: PlayerInput,
    pub start: bool,
    pub restart: bool,
    pub toggle_ai: bool,
    pub pause: bool,
}
