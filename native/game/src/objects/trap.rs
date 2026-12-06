// Trap.js: hold Interact near the trap, then move it with Left / Right.

use crate::engine::{GAME_WIDTH, GAME_HEIGHT};
use crate::physics::Body;

pub const TEXTURE: &str = "ground-trap";
pub const WIDTH: f64 = 222.0;
pub const HEIGHT: f64 = 41.0;

#[derive(Default)]
pub struct Trap {
    following: bool,
}

impl Trap {
    pub fn overlap(&mut self, interact: bool) {
        self.following = interact;
    }

    pub fn update(&mut self, body: &mut Body, scroll_speed: f64, interact: bool, left: bool, right: bool) {
        let x = body.position_px().0;
        body.set_velocity_x_px(if self.following { 0.0 } else { scroll_speed });
        let edge = x + WIDTH / 2.0;
        body.set_trap_dynamic(edge > 0.0 && edge <= f64::from(GAME_WIDTH));
        if self.following {
            if !interact {
                self.following = false;
            } else if left && x > 200.0 {
                body.set_velocity_x_px(-400.0);
            } else if right && f64::from(GAME_WIDTH) / 3.0 > x - WIDTH / 2.0 {
                body.set_velocity_x_px(400.0);
            }
        }
    }

    pub fn body(x: f64, height_above_floor: f64) -> Body {
        Body::trap((x, f64::from(GAME_HEIGHT) - height_above_floor - HEIGHT / 2.0), WIDTH, HEIGHT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::World;

    #[test]
    fn trap_settles_and_follows_only_while_interact_is_held() {
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let id = world.add(Trap::body(400.0, 0.0));
        let mut trap = Trap::default();
        for _ in 0..120 {
            trap.update(&mut world.bodies[id], 0.0, false, false, false);
            world.step(crate::FIXED_STEP, &mut |_, _| true);
        }
        let (x, y) = world.bodies[id].position_px();
        assert!((x - 400.0).abs() < 0.1);
        // Live Phaser 2.6.2 trace after 120 steps: y = 1059.6007538.
        assert!((y - 1059.6007538).abs() < 0.005, "{y}");
        assert!(world.bodies[id].angle.abs() < 0.001);
        trap.overlap(true);
        for _ in 0..30 {
            trap.update(&mut world.bodies[id], 0.0, true, false, true);
            world.step(crate::FIXED_STEP, &mut |_, _| true);
        }
        assert!(world.bodies[id].position_px().0 > x + 180.0);
        trap.update(&mut world.bodies[id], 0.0, false, false, true);
        trap.update(&mut world.bodies[id], 0.0, false, false, true);
        assert_eq!(world.bodies[id].velocity_px().0, 0.0);
    }
    #[test]
    fn falling_trap_lands_on_a_platform() {
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let id = world.add(Trap::body(500.0, 700.0));
        world.add(Body::kinematic_box((500.0, 580.0), 500.0, 40.0, 0.0));
        let mut trap = Trap::default();
        for _ in 0..180 {
            trap.update(&mut world.bodies[id], 0.0, false, false, false);
            world.step(crate::FIXED_STEP, &mut |_, _| true);
        }
        let (x, y) = world.bodies[id].position_px();
        assert!((x - 500.0).abs() < 0.5, "{x}");
        assert!((y - 539.6).abs() < 0.5, "{y}");
    }

    #[test]
    fn trap_angular_damping_stops_rotation_before_integration() {
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let mut body = Trap::body(400.0, 600.0);
        body.set_trap_dynamic(true);
        body.angle = 0.1;
        body.angular_velocity = 3.0;
        let id = world.add(body);
        world.step(crate::FIXED_STEP, &mut |_, _| true);
        assert_eq!(world.bodies[id].angular_velocity, 0.0);
        assert_eq!(world.bodies[id].angle, 0.1);
        assert!(world.bodies[id].velocity_px().1 > 0.0, "linear gravity must still act");
    }

}
