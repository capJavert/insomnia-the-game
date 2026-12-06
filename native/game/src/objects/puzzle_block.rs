// PuzzleObstacle.js: kinematic blocks can be dragged while the player is at floor level.

use crate::physics::Body;

pub const TEXTURE: &str = "puzzle-obstacle";
pub const WIDTH: f64 = 250.0;
pub const HEIGHT: f64 = 600.0;

#[derive(Default)]
pub struct PuzzleBlock {
    pub following: bool,
}

impl PuzzleBlock {
    pub fn update(&mut self, body: &mut Body, scroll_speed: f64, at_floor: bool, interact: bool, left: bool, right: bool) {
        body.set_velocity_x_px(if self.following { 0.0 } else { scroll_speed });
        if self.following && at_floor {
            if !interact {
                self.following = false;
            } else {
                let x = body.position_px().0;
                if left && x > 200.0 {
                    body.set_velocity_x_px(-400.0);
                } else if right && 640.0 > x - WIDTH / 2.0 {
                    body.set_velocity_x_px(400.0);
                }
            }
        }
    }
}
