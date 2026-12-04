use crate::geometry::Vec2;

const ANALOG_DEADZONE_SQ: f32 = 0.0025;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PlayerInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub swing: bool,
    pub analog_axis: Option<Vec2>,
}

impl PlayerInput {
    pub fn has_any_input(&self) -> bool {
        let analog_active: bool = match self.analog_axis {
            Some(axis) => axis.length_squared() > ANALOG_DEADZONE_SQ,
            None => false,
        };
        self.up || self.down || self.left || self.right || self.swing || analog_active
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

        let digital: Vec2 = Vec2::new(dx, dy);
        if digital.length_squared() > 0.0 {
            return digital;
        }

        if let Some(analog) = self.analog_axis {
            if analog.length_squared() > ANALOG_DEADZONE_SQ {
                return analog;
            }
        }

        Vec2::zero()
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct InputState {
    pub player1: PlayerInput,
    pub player2: PlayerInput,
    pub start: bool,
    pub restart: bool,
    pub toggle_ai: bool,
    pub pause: bool,
}
