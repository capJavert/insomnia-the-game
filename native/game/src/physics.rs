// The subset of p2.js 0.7.0 (as bundled with Phaser 2.6.2) the game uses, with
// p2's algorithm and constants; see native/PHYSICS.md. Positions are in p2's
// own space: metres, y up. Phaser's conversion is `px = -20 * m` on both axes.
//
// Only linear motion is modelled: every dynamic body in the game uses
// fixedRotation, so the angular terms of p2's equations are always zero.

/// Phaser.Physics.P2#pxmi: pixels to p2 metres.
pub fn pxmi(v: f64) -> f64 {
    v * -0.05
}

/// Phaser.Physics.P2#mpxi: p2 metres to pixels.
pub fn mpxi(v: f64) -> f64 {
    v * -20.0
}

type V2 = [f64; 2];

fn dot(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn add(a: V2, b: V2) -> V2 {
    [a[0] + b[0], a[1] + b[1]]
}

fn scale(a: V2, s: f64) -> V2 {
    [a[0] * s, a[1] * s]
}

fn rotate(a: V2, angle: f64) -> V2 {
    let (sin, cos) = angle.sin_cos();
    [cos * a[0] - sin * a[1], sin * a[0] + cos * a[1]]
}

fn rotate90cw(a: V2) -> V2 {
    [a[1], -a[0]]
}

/// p2 default world gravity as Main.js sets it: 1800 px/s² down.
pub const GRAVITY: V2 = [0.0, -90.0];
const SOLVER_ITERATIONS: usize = 10;
const SOLVER_TOLERANCE: f64 = 1e-7;

// p2's default ContactMaterial, used by every pair (Material.js never applies
// its own values, see PHYSICS.md).
const FRICTION: f64 = 0.3;
const STIFFNESS: f64 = 1e6;
const RELAXATION: f64 = 4.0;
const FRICTION_STIFFNESS: f64 = 1e6;
const FRICTION_RELAXATION: f64 = 4.0;
// ContactMaterial's default; runNarrowphase copies it over the narrowphase's own 0.01.
const CONTACT_SKIN_SIZE: f64 = 0.005;
/// p2 body default.
pub const DEFAULT_DAMPING: f64 = 0.1;

pub type BodyId = usize;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BodyType {
    Dynamic,
    Static,
    Kinematic,
}

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Circle { radius: f64 },
    /// Infinite plane through the body position, normal (0, 1) rotated by the body angle.
    Plane,
}

impl Shape {
    /// p2 Shape type constants; narrowphase orders the pair by them.
    fn type_id(&self) -> u32 {
        match self {
            Shape::Circle { .. } => 1,
            Shape::Plane => 4,
        }
    }
}

pub struct Body {
    pub kind: BodyType,
    pub position: V2,
    pub angle: f64,
    pub velocity: V2,
    force: V2,
    mass: f64,
    inv_mass: f64,
    pub damping: f64,
    pub shape: Shape,
    /// Whether this body belongs to a Phaser sprite; only pairs of two such
    /// bodies go through the postBroadphase filter (World.postBroadphaseHandler).
    pub sprite: bool,
    // Solver scratch.
    inv_mass_solve: f64,
    vlambda: V2,
}

impl Body {
    fn new(kind: BodyType, position_px: (f64, f64), angle: f64, mass: f64, shape: Shape, sprite: bool) -> Self {
        let inv_mass = if kind == BodyType::Dynamic && mass > 0.0 { 1.0 / mass } else { 0.0 };
        Self {
            kind,
            position: [pxmi(position_px.0), pxmi(position_px.1)],
            angle,
            velocity: [0.0; 2],
            force: [0.0; 2],
            mass,
            inv_mass,
            damping: DEFAULT_DAMPING,
            shape,
            sprite,
            inv_mass_solve: 0.0,
            vlambda: [0.0; 2],
        }
    }

    /// A sprite's dynamic circle body (`physics.p2.enable` + `setCircle`, fixedRotation).
    pub fn dynamic_circle(position_px: (f64, f64), radius_px: f64, mass: f64) -> Self {
        Self::new(BodyType::Dynamic, position_px, 0.0, mass, Shape::Circle { radius: -pxmi(radius_px) }, true)
    }

    /// A world bound plane (World.setBounds).
    pub fn plane(position_px: (f64, f64), angle: f64) -> Self {
        Self::new(BodyType::Static, position_px, angle, 0.0, Shape::Plane, false)
    }

    pub fn position_px(&self) -> (f64, f64) {
        (mpxi(self.position[0]), mpxi(self.position[1]))
    }

    pub fn velocity_px(&self) -> (f64, f64) {
        (mpxi(self.velocity[0]), mpxi(self.velocity[1]))
    }

    /// Body.velocity.x = px / s, as Phaser's InversePointProxy sets it.
    pub fn set_velocity_x_px(&mut self, px: f64) {
        self.velocity[0] = pxmi(px);
    }

    pub fn set_velocity_y_px(&mut self, px: f64) {
        self.velocity[1] = pxmi(px);
    }
}

/// A narrowphase contact, kept until the next step like p2's
/// `narrowphase.contactEquations` (game code reads it between steps).
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub body_a: BodyId,
    pub body_b: BodyId,
    /// Contact normal, pointing out of body A.
    pub normal_a: V2,
    /// Contact points relative to each body's position.
    point_a: V2,
    point_b: V2,
}

#[derive(Clone, Copy, PartialEq)]
enum EquationKind {
    Contact,
    Friction,
}

/// One solver row (p2 ContactEquation / FrictionEquation) with linear terms
/// only: G = [-dir, dir] between bodies A and B.
struct Equation {
    kind: EquationKind,
    body_a: BodyId,
    body_b: BodyId,
    /// Normal for contacts, tangent for friction.
    dir: V2,
    contact: usize,
    min_force: f64,
    max_force: f64,
    a: f64,
    b: f64,
    epsilon: f64,
}

impl Equation {
    /// Equation.update: SPOOK parameters from stiffness k, relaxation d, step h.
    fn spook(k: f64, d: f64, h: f64) -> (f64, f64, f64) {
        (4.0 / (h * (1.0 + 4.0 * d)), (4.0 * d) / (1.0 + 4.0 * d), 4.0 / (h * h * k * (1.0 + 4.0 * d)))
    }
}

pub struct World {
    pub bodies: Vec<Body>,
    pub contacts: Vec<Contact>,
}

impl World {
    /// The P2 world as Main.create leaves it: gravity set and four bound planes
    /// around `(x, y, width, height)` in pixels (game.world.setBounds, applied
    /// when the P2 system starts).
    pub fn with_bounds(x: f64, y: f64, width: f64, height: f64) -> Self {
        use std::f64::consts::{FRAC_PI_2, PI};
        let mut world = Self { bodies: Vec::new(), contacts: Vec::new() };
        world.add(Body::plane((x, y), FRAC_PI_2));
        world.add(Body::plane((x + width, y), -FRAC_PI_2));
        world.add(Body::plane((x, y), -PI));
        world.add(Body::plane((x, y + height), 0.0));
        world
    }

    pub fn add(&mut self, body: Body) -> BodyId {
        self.bodies.push(body);
        self.bodies.len() - 1
    }

    /// World.internalStep. `filter` is Phaser's postBroadphase callback
    /// (Main.handleContact): called for pairs of two sprite bodies whose
    /// bounds overlap; returning false drops the pair before any collision.
    pub fn step(&mut self, h: f64, filter: &mut dyn FnMut(BodyId, BodyId) -> bool) {
        // Gravity force and damping for dynamic bodies.
        for body in self.bodies.iter_mut().filter(|b| b.kind == BodyType::Dynamic) {
            body.force = add(body.force, scale(GRAVITY, body.mass));
            body.velocity = scale(body.velocity, (1.0 - body.damping).powf(h));
        }

        // Broadphase + postBroadphase filter + narrowphase.
        self.contacts.clear();
        for i in 0..self.bodies.len() {
            for j in i + 1..self.bodies.len() {
                let (bi, bj) = (&self.bodies[i], &self.bodies[j]);
                // Broadphase.canCollide: at least one dynamic body.
                if bi.kind != BodyType::Dynamic && bj.kind != BodyType::Dynamic {
                    continue;
                }
                if !self.bounds_overlap(i, j) {
                    continue;
                }
                if bi.sprite && bj.sprite && !filter(i, j) {
                    continue;
                }
                // runNarrowphase: the shape with the lower type id goes first.
                let (first, second) = if bi.shape.type_id() < bj.shape.type_id() { (i, j) } else { (j, i) };
                if let Some(contact) = self.narrowphase(first, second) {
                    self.contacts.push(contact);
                }
            }
        }

        // One contact and one friction equation per contact, contacts first
        // (as the island manager appends them).
        let mut equations = Vec::with_capacity(self.contacts.len() * 2);
        for (index, contact) in self.contacts.iter().enumerate() {
            let (a, b, epsilon) = Equation::spook(STIFFNESS, RELAXATION, h);
            equations.push(Equation {
                kind: EquationKind::Contact,
                body_a: contact.body_a,
                body_b: contact.body_b,
                dir: contact.normal_a,
                contact: index,
                min_force: 0.0,
                max_force: f64::MAX,
                a,
                b,
                epsilon,
            });
        }
        for (index, contact) in self.contacts.iter().enumerate() {
            let (a, b, epsilon) = Equation::spook(FRICTION_STIFFNESS, FRICTION_RELAXATION, h);
            // runNarrowphase: slipForce = friction * |g| * reduced mass, where the
            // reduced mass is the dynamic body's mass against static/kinematic ones.
            let (ba, bb) = (&self.bodies[contact.body_a], &self.bodies[contact.body_b]);
            let reduced_mass = if ba.kind != BodyType::Dynamic {
                bb.mass
            } else if bb.kind != BodyType::Dynamic {
                ba.mass
            } else {
                ba.mass * bb.mass / (ba.mass + bb.mass)
            };
            let slip_force = FRICTION * dot(GRAVITY, GRAVITY).sqrt() * reduced_mass;
            equations.push(Equation {
                kind: EquationKind::Friction,
                body_a: contact.body_a,
                body_b: contact.body_b,
                dir: rotate90cw(contact.normal_a),
                contact: index,
                min_force: -slip_force,
                max_force: slip_force,
                a,
                b,
                epsilon,
            });
        }
        if !equations.is_empty() {
            self.solve(&equations, h);
        }

        // Body.integrate (semi-implicit Euler), then zero forces.
        for body in &mut self.bodies {
            body.velocity = add(body.velocity, scale(body.force, body.inv_mass * h));
            body.position = add(body.position, scale(body.velocity, h));
            body.force = [0.0; 2];
        }
    }

    /// Broadphase AABB test. Planes count as overlapping everything; the
    /// narrowphase decides.
    fn bounds_overlap(&self, i: BodyId, j: BodyId) -> bool {
        let aabb = |b: &Body| match b.shape {
            Shape::Circle { radius } => Some((sub(b.position, [radius; 2]), add(b.position, [radius; 2]))),
            Shape::Plane => None,
        };
        match (aabb(&self.bodies[i]), aabb(&self.bodies[j])) {
            (Some((lo_i, hi_i)), Some((lo_j, hi_j))) => {
                lo_i[0] <= hi_j[0] && lo_j[0] <= hi_i[0] && lo_i[1] <= hi_j[1] && lo_j[1] <= hi_i[1]
            }
            _ => true,
        }
    }

    fn narrowphase(&self, first: BodyId, second: BodyId) -> Option<Contact> {
        let (bi, bj) = (&self.bodies[first], &self.bodies[second]);
        match (bi.shape, bj.shape) {
            (Shape::Circle { radius }, Shape::Plane) => {
                // Narrowphase.circlePlane: contact body A is the plane.
                let normal = rotate([0.0, 1.0], bj.angle);
                let plane_to_circle = sub(bi.position, bj.position);
                let distance = dot(normal, plane_to_circle);
                if distance > radius {
                    return None;
                }
                Some(Contact {
                    body_a: second,
                    body_b: first,
                    normal_a: normal,
                    point_a: sub(plane_to_circle, scale(normal, distance)),
                    point_b: scale(normal, -radius),
                })
            }
            _ => None,
        }
    }

    /// GSSolver.solve with frictionIterations = 0.
    fn solve(&mut self, equations: &[Equation], h: f64) {
        for body in &mut self.bodies {
            body.inv_mass_solve = if body.kind == BodyType::Kinematic { 0.0 } else { body.inv_mass };
            body.vlambda = [0.0; 2];
        }

        // Per equation: G = [-dir, dir]; B and invC from the state before solving.
        let gmult = |e: &Equation, va: V2, vb: V2| dot(e.dir, sub(vb, va));
        let mut rhs = Vec::with_capacity(equations.len());
        let mut inv_c = Vec::with_capacity(equations.len());
        for e in equations {
            let (ba, bb) = (&self.bodies[e.body_a], &self.bodies[e.body_b]);
            let gw = gmult(e, ba.velocity, bb.velocity);
            let gimf = gmult(e, scale(ba.force, ba.inv_mass_solve), scale(bb.force, bb.inv_mass_solve));
            let b = match e.kind {
                EquationKind::Contact => {
                    // ContactEquation.computeB: penetration along the normal plus the skin.
                    let contact = &self.contacts[e.contact];
                    let world_a = add(ba.position, contact.point_a);
                    let world_b = add(bb.position, contact.point_b);
                    let gq = dot(e.dir, sub(world_b, world_a)) + CONTACT_SKIN_SIZE;
                    -gq * e.a - gw * e.b - h * gimf
                }
                EquationKind::Friction => -gw * e.b - h * gimf,
            };
            rhs.push(b);
            let gimgt = dot(e.dir, e.dir) * (ba.inv_mass_solve + bb.inv_mass_solve);
            inv_c.push(1.0 / (gimgt + e.epsilon));
        }

        let mut lambda = vec![0.0; equations.len()];
        let tolerance_squared = (SOLVER_TOLERANCE * equations.len() as f64).powi(2);
        for _ in 0..SOLVER_ITERATIONS {
            let mut delta_total = 0.0;
            for (index, e) in equations.iter().enumerate() {
                let gw_lambda = gmult(e, self.bodies[e.body_a].vlambda, self.bodies[e.body_b].vlambda);
                let mut delta = inv_c[index] * (rhs[index] - gw_lambda - e.epsilon * lambda[index]);
                let next = lambda[index] + delta;
                if next < e.min_force * h {
                    delta = e.min_force * h - lambda[index];
                } else if next > e.max_force * h {
                    delta = e.max_force * h - lambda[index];
                }
                lambda[index] += delta;
                // Equation.addToWlambda
                let body_a = &mut self.bodies[e.body_a];
                body_a.vlambda = sub(body_a.vlambda, scale(e.dir, body_a.inv_mass_solve * delta));
                let body_b = &mut self.bodies[e.body_b];
                body_b.vlambda = add(body_b.vlambda, scale(e.dir, body_b.inv_mass_solve * delta));
                delta_total += delta.abs();
            }
            if delta_total * delta_total <= tolerance_squared {
                break;
            }
        }
        for body in &mut self.bodies {
            body.velocity = add(body.velocity, body.vlambda);
        }
    }
}
