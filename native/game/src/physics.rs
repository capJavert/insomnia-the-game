// The subset of p2.js 0.7.0 (as bundled with Phaser 2.6.2) the game uses, with
// p2's algorithm and constants; see native/PHYSICS.md. Positions are in p2's
// own space: metres, y up. Phaser's conversion is `px = -20 * m` on both axes.
//
// Player bodies have fixed rotation. Traps also use angular contact terms.

use std::sync::Arc;

/// Phaser.Physics.P2#pxmi: pixels to p2 metres.
pub fn pxmi(v: f64) -> f64 {
    v * -0.05
}

/// Phaser.Physics.P2#mpxi: p2 metres to pixels.
pub fn mpxi(v: f64) -> f64 {
    v * -20.0
}

type V2 = [f64; 2];

fn cross(a: V2, b: V2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn unit(v: V2) -> V2 {
    let length = dot(v, v).sqrt();
    if length > 0.0 { scale(v, 1.0 / length) } else { v }
}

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
struct Aabb {
    lower: V2,
    upper: V2,
}

impl Aabb {
    fn translated(self, position: V2) -> Self {
        Self { lower: add(self.lower, position), upper: add(self.upper, position) }
    }
}

/// Convex fixtures in metres, relative to the body, with its fixed rotation
/// already applied. Rocks share one copy of their two PhysicsEditor fixtures.
#[derive(Debug)]
pub struct ConvexFixtures {
    polygons: Vec<Vec<V2>>,
    bounds: Aabb,
}

impl ConvexFixtures {
    pub fn from_pixels(polygons: impl IntoIterator<Item = Vec<V2>>, angle: f64) -> Self {
        let polygons: Vec<Vec<_>> = polygons.into_iter().map(|vertices| {
            vertices.into_iter().map(|[x, y]| rotate([pxmi(x), pxmi(y)], angle)).collect()
        }).collect();

        let mut lower = [f64::INFINITY; 2];
        let mut upper = [f64::NEG_INFINITY; 2];
        for &[x, y] in polygons.iter().flatten() {
            lower = [lower[0].min(x), lower[1].min(y)];
            upper = [upper[0].max(x), upper[1].max(y)];
        }
        Self { polygons, bounds: Aabb { lower, upper } }
    }
}

#[derive(Debug)]
enum Shape {
    Circle { radius: f64 },
    /// Infinite plane through the body position, normal (0, 1) rotated by the body angle.
    Plane,
    Convex(Arc<ConvexFixtures>),
}

impl Shape {
    /// p2 Shape type constants; narrowphase orders the pair by them.
    fn type_id(&self) -> u32 {
        match self {
            Shape::Circle { .. } => 1,
            Shape::Plane => 4,
            Shape::Convex(_) => 8,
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
    pub angular_velocity: f64,
    pub angular_damping: f64,
    inv_inertia: f64,
    angular_lambda: f64,
    shape: Shape,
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
            angular_velocity: 0.0,
            angular_damping: DEFAULT_DAMPING,
            inv_inertia: 0.0,
            angular_lambda: 0.0,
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

    pub fn kinematic_circle(position_px: (f64, f64), radius_px: f64) -> Self {
        Self::new(BodyType::Kinematic, position_px, 0.0, 0.0, Shape::Circle { radius: -pxmi(radius_px) }, true)
    }

    pub fn kinematic_convex(position_px: (f64, f64), fixtures: Arc<ConvexFixtures>) -> Self {
        Self::new(BodyType::Kinematic, position_px, 0.0, 0.0, Shape::Convex(fixtures), true)
    }

    pub fn kinematic_box(position_px: (f64, f64), width_px: f64, height_px: f64, angle: f64) -> Self {
        let (w, h) = (width_px / 2.0, height_px / 2.0);
        // p2.Box vertex order, expressed in screen coordinates.
        let fixtures = ConvexFixtures::from_pixels([vec![[w, h], [-w, h], [-w, -h], [w, -h]]], angle);
        Self::kinematic_convex(position_px, Arc::new(fixtures))
    }

    pub fn trap(position_px: (f64, f64), width: f64, height: f64) -> Self {
        let mut body = Self::kinematic_box(position_px, width, height, 0.0);
        body.mass = 4.0;
        body.angular_damping = 1.0;
        body.inv_inertia = 12.0 / (pxmi(width).powi(2) + pxmi(height).powi(2));
        body
    }

    pub fn set_trap_dynamic(&mut self, dynamic: bool) {
        self.kind = if dynamic { BodyType::Dynamic } else { BodyType::Kinematic };
        self.mass = if dynamic { 1.0 } else { 4.0 };
        self.inv_mass = if dynamic { 1.0 } else { 0.0 };
    }

    fn bounds(&self) -> Aabb {
        let local = match &self.shape {
            Shape::Circle { radius } => Aabb { lower: [-radius; 2], upper: [*radius; 2] },
            Shape::Convex(fixtures) => {
                if self.angle == 0.0 { fixtures.bounds } else {
                    let mut bounds = Aabb { lower: [f64::INFINITY; 2], upper: [f64::NEG_INFINITY; 2] };
                    for &vertex in fixtures.polygons.iter().flatten() {
                        let vertex = rotate(vertex, self.angle);
                        for axis in 0..2 {
                            bounds.lower[axis] = bounds.lower[axis].min(vertex[axis]);
                            bounds.upper[axis] = bounds.upper[axis].max(vertex[axis]);
                        }
                    }
                    bounds
                }
            }
            Shape::Plane => {
                // p2.Plane.computeAABB uses the signed angle remainder.
                let mut lower = [f64::NEG_INFINITY; 2];
                let mut upper = [f64::INFINITY; 2];
                match self.angle {
                    0.0 => upper[1] = 0.0,
                    std::f64::consts::FRAC_PI_2 => lower[0] = 0.0,
                    _ => {}
                }
                Aabb { lower, upper }
            }
        };
        local.translated(self.position)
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
    friction_group: usize,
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
    axis_list: Vec<(BodyId, Aabb)>,
}

impl World {
    /// The P2 world as Main.create leaves it: gravity set and four bound planes
    /// around `(x, y, width, height)` in pixels (game.world.setBounds, applied
    /// when the P2 system starts).
    pub fn with_bounds(x: f64, y: f64, width: f64, height: f64) -> Self {
        use std::f64::consts::{FRAC_PI_2, PI};
        let mut world = Self { bodies: Vec::new(), contacts: Vec::new(), axis_list: Vec::new() };
        world.add(Body::plane((x, y), FRAC_PI_2));
        world.add(Body::plane((x + width, y), -FRAC_PI_2));
        world.add(Body::plane((x, y), -PI));
        world.add(Body::plane((x, y + height), 0.0));
        world
    }

    pub fn add(&mut self, body: Body) -> BodyId {
        let id = self.bodies.len();
        self.axis_list.push((id, body.bounds()));
        self.bodies.push(body);
        id
    }

    /// Disables a consumed kinematic object without changing the other body IDs.
    pub fn deactivate_kinematic(&mut self, id: BodyId) {
        let body = &mut self.bodies[id];

        body.velocity = [0.0; 2];
        self.axis_list.retain(|(active, _)| *active != id);
    }

    /// World.internalStep. `filter` is Phaser's postBroadphase callback
    /// (Main.handleContact): called for pairs of two sprite bodies whose
    /// bounds overlap; returning false drops the pair before any collision.
    #[cfg(test)]
    pub fn step(&mut self, h: f64, filter: &mut dyn FnMut(BodyId, BodyId) -> bool) {
        self.step_with_effects(h, &mut |a, b, _| filter(a, b));
    }

    /// Broadphase gameplay callbacks can change velocity before contacts and integration.
    pub fn step_with_effects(&mut self, h: f64, filter: &mut dyn FnMut(BodyId, BodyId, &mut [Body]) -> bool) {
        // Gravity force and damping for dynamic bodies.
        for body in self.bodies.iter_mut().filter(|b| b.kind == BodyType::Dynamic) {
            body.force = add(body.force, scale(GRAVITY, body.mass));
            body.velocity = scale(body.velocity, (1.0 - body.damping).powf(h));
            body.angular_velocity *= (1.0 - body.angular_damping).powf(h);
        }

        // Broadphase + postBroadphase filter + narrowphase.
        self.contacts.clear();
        for (id, bounds) in &mut self.axis_list {
            *bounds = self.bodies[*id].bounds();
        }
        // SAPBroadphase sweeps along x and keeps the previous order for ties.
        self.axis_list.sort_by(|(_, a), (_, b)| a.lower[0].total_cmp(&b.lower[0]));
        for (index, &(i, a)) in self.axis_list.iter().enumerate() {
            for &(j, b) in &self.axis_list[index + 1..] {
                if b.lower[0] > a.upper[0] {
                    break;
                }
                let (bi, bj) = (&self.bodies[i], &self.bodies[j]);
                if bi.kind != BodyType::Dynamic && bj.kind != BodyType::Dynamic {
                    continue;
                }
                if a.lower[1] > b.upper[1] || b.lower[1] > a.upper[1] {
                    continue;
                }
                if bi.sprite && bj.sprite && !filter(i, j, &mut self.bodies) {
                    continue;
                }
                let (bi, bj) = (&self.bodies[i], &self.bodies[j]);
                // runNarrowphase puts the shape with the lower type id first.
                let (first, second) = if bi.shape.type_id() < bj.shape.type_id() { (i, j) } else { (j, i) };
                let start = self.contacts.len();
                Self::narrowphase(&self.bodies, &mut self.contacts, first, second);
                for index in start..self.contacts.len() {
                    if self.contacts[index].friction_group == usize::MAX {
                        self.contacts[index].friction_group = index;
                    }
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
            if self.contacts[..index].iter().any(|c| c.friction_group == contact.friction_group) {
                continue;
            }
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
                dir: rotate90cw(self.friction_frame(index).0),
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
            body.angle += body.angular_velocity * h;
            body.force = [0.0; 2];
        }
    }

    fn narrowphase(bodies: &[Body], contacts: &mut Vec<Contact>, first: BodyId, second: BodyId) {
        let (bi, bj) = (&bodies[first], &bodies[second]);
        match (&bi.shape, &bj.shape) {
            (Shape::Circle { radius }, Shape::Plane) => {
                // Narrowphase.circlePlane: contact body A is the plane.
                let normal = rotate([0.0, 1.0], bj.angle);
                let plane_to_circle = sub(bi.position, bj.position);
                let distance = dot(normal, plane_to_circle);
                if distance <= *radius {
                    contacts.push(Contact {
                    friction_group: usize::MAX,
                        body_a: second,
                        body_b: first,
                        normal_a: normal,
                        point_a: sub(plane_to_circle, scale(normal, distance)),
                        point_b: scale(normal, -radius),
                    });
                }
            }
            (Shape::Plane, Shape::Convex(fixtures)) => {
                let normal = rotate([0.0, 1.0], bi.angle);
                for vertices in &fixtures.polygons {
                    let start = contacts.len();
                    for &vertex in vertices {
                        let point = rotate(vertex, bj.angle);
                        let relative = sub(add(bj.position, point), bi.position);
                        let distance = dot(relative, normal);
                        if distance <= 0.0 {
                            contacts.push(Contact {
                    friction_group: usize::MAX,
                                body_a: first, body_b: second, normal_a: normal,
                                point_a: sub(relative, scale(normal, distance)), point_b: point,
                            });
                        }
                    }
                    for contact in &mut contacts[start..] { contact.friction_group = start; }
                }
            }
            (Shape::Circle { radius }, Shape::Convex(fixtures)) => {
                let center = sub(bi.position, bj.position);
                for vertices in &fixtures.polygons {
                    let rotated: Vec<_>;
                    let vertices = if bj.angle != 0.0 {
                        rotated = vertices.iter().map(|&v| rotate(v, bj.angle)).collect();
                        &rotated
                    } else { vertices };
                    if let Some((normal, point)) = circle_convex(center, *radius, vertices) {
                        contacts.push(Contact {
                    friction_group: usize::MAX,
                            body_a: first,
                            body_b: second,
                            normal_a: normal,
                            point_a: scale(normal, *radius),
                            point_b: point,
                        });
                    }
                }
            }
            (Shape::Convex(a), Shape::Convex(b)) => {
                for polygon_a in &a.polygons {
                    let vertices_a: Vec<_> = polygon_a.iter().map(|&v| add(bi.position, rotate(v, bi.angle))).collect();
                    for polygon_b in &b.polygons {
                        let vertices_b: Vec<_> = polygon_b.iter().map(|&v| add(bj.position, rotate(v, bj.angle))).collect();
                        let start = contacts.len();
                        convex_contacts(first, second, bi.position, bj.position, &vertices_a, &vertices_b, contacts);
                        for contact in &mut contacts[start..] { contact.friction_group = start; }
                    }
                }
            }
            _ => {}
        }
    }

    /// p2.createFrictionFromAverage, oriented to the first contact's body pair.
    fn friction_frame(&self, index: usize) -> (V2, V2, V2) {
        let first = &self.contacts[index];
        let (mut normal, mut point_a, mut point_b) = ([0.0; 2], [0.0; 2], [0.0; 2]);
        let mut count = 0.0;
        for contact in &self.contacts {
            if contact.friction_group != first.friction_group { continue; }
            if contact.body_a == first.body_a {
                normal = add(normal, contact.normal_a);
                point_a = add(point_a, contact.point_a);
                point_b = add(point_b, contact.point_b);
            } else {
                normal = sub(normal, contact.normal_a);
                point_a = add(point_a, contact.point_b);
                point_b = add(point_b, contact.point_a);
            }
            count += 1.0;
        }
        (unit(normal), scale(point_a, 1.0 / count), scale(point_b, 1.0 / count))
    }

    /// GSSolver.solve with frictionIterations = 0.
    fn solve(&mut self, equations: &[Equation], h: f64) {
        for body in &mut self.bodies {
            body.inv_mass_solve = if body.kind == BodyType::Kinematic { 0.0 } else { body.inv_mass };
            body.vlambda = [0.0; 2];
            body.angular_lambda = 0.0;
        }

        // Per equation: G = [-dir, dir]; B and invC from the state before solving.
        let gmult = |e: &Equation, va: V2, vb: V2| dot(e.dir, sub(vb, va));
        let inv_inertia = |body: &Body| if body.kind == BodyType::Dynamic { body.inv_inertia } else { 0.0 };
        let angular_g: Vec<_> = equations.iter().map(|e| {
            let contact = &self.contacts[e.contact];
            let (point_a, point_b) = if e.kind == EquationKind::Friction {
                let (_, a, b) = self.friction_frame(e.contact);
                (a, b)
            } else {
                (contact.point_a, contact.point_b)
            };
            (-cross(point_a, e.dir), cross(point_b, e.dir))
        }).collect();
        let mut rhs = Vec::with_capacity(equations.len());
        let mut inv_c = Vec::with_capacity(equations.len());
        for (index, e) in equations.iter().enumerate() {
            let (ba, bb) = (&self.bodies[e.body_a], &self.bodies[e.body_b]);
            let (ga, gb) = angular_g[index];
            let gw = gmult(e, ba.velocity, bb.velocity) + ga * ba.angular_velocity + gb * bb.angular_velocity;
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
            let gimgt = dot(e.dir, e.dir) * (ba.inv_mass_solve + bb.inv_mass_solve)
                + ga * ga * inv_inertia(ba) + gb * gb * inv_inertia(bb);
            inv_c.push(1.0 / (gimgt + e.epsilon));
        }

        let mut lambda = vec![0.0; equations.len()];
        let tolerance_squared = (SOLVER_TOLERANCE * equations.len() as f64).powi(2);
        for _ in 0..SOLVER_ITERATIONS {
            let mut delta_total = 0.0;
            for (index, e) in equations.iter().enumerate() {
                let (ga, gb) = angular_g[index];
                let gw_lambda = gmult(e, self.bodies[e.body_a].vlambda, self.bodies[e.body_b].vlambda)
                    + ga * self.bodies[e.body_a].angular_lambda + gb * self.bodies[e.body_b].angular_lambda;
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
                body_a.angular_lambda += ga * inv_inertia(body_a) * delta;
                let body_b = &mut self.bodies[e.body_b];
                body_b.vlambda = add(body_b.vlambda, scale(e.dir, body_b.inv_mass_solve * delta));
                body_b.angular_lambda += gb * inv_inertia(body_b) * delta;
                delta_total += delta.abs();
            }
            if delta_total * delta_total <= tolerance_squared {
                break;
            }
        }
        for body in &mut self.bodies {
            body.velocity = add(body.velocity, body.vlambda);
            body.angular_velocity += body.angular_lambda;
        }
    }
}


// p2.circleConvex, also used for boxes. Work in the convex body's frame
// with its vertices already rotated. p2 chooses the closest valid edge
// candidate, or the first vertex inside the circle when no edge qualifies.
fn circle_convex(center: V2, radius: f64, vertices: &[V2]) -> Option<(V2, V2)> {
    let edges = || vertices.iter().zip(vertices.iter().cycle().skip(1));
    let mut closest = None;
    let mut min_distance = f64::INFINITY;
    for (&start, &end) in edges() {
        let outward = rotate90cw(unit(sub(end, start)));
        let candidate = sub(center, scale(outward, radius));
        // pointInConvex excludes the boundary. All fixtures wind CCW.
        if edges().all(|(&a, &b)| cross(sub(a, candidate), sub(b, candidate)) > 0.0) {
            let distance = dot(sub(start, candidate), outward).abs();
            if distance < min_distance {
                min_distance = distance;
                closest = Some((unit(sub(candidate, center)), add(candidate, scale(outward, distance))));
            }
        }
    }
    closest.or_else(|| {
        vertices.iter().find_map(|&vertex| {
            let delta = sub(vertex, center);
            (dot(delta, delta) < radius * radius).then(|| (unit(delta), vertex))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trap_platform_friction_matches_floor_friction() {
        let run = |platform: bool| {
            let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
            let floor = if platform { 560.0 } else { 1080.0 };
            if platform { world.add(Body::kinematic_box((500.0, 580.0), 500.0, 40.0, 0.0)); }
            let mut trap = Body::trap((500.0, floor - 20.4), 222.0, 41.0);
            trap.set_trap_dynamic(true);
            trap.set_velocity_x_px(400.0);
            let id = world.add(trap);
            world.step(1.0 / 60.0, &mut |_, _| true);
            assert_eq!(world.contacts.len(), 2);
            world.bodies[id].velocity_px().0
        };
        let (floor, platform) = (run(false), run(true));
        assert!((floor - platform).abs() < 0.001, "floor {floor}, platform {platform}");
        assert!((platform - (400.0 * 0.9_f64.powf(1.0 / 60.0) - 9.0)).abs() < 0.01);
    }

    #[test]
    fn solid_contacts_match_bundled_p2() {
        let json: serde_json::Value = serde_json::from_str(include_str!(
            "../../../static/assets/objects/rock-physics.json"
        )).unwrap();
        let rock_fixtures = json["rock"].as_array().unwrap().iter().map(|fixture| {
            fixture["shape"].as_array().unwrap().chunks_exact(2).map(|xy| {
                [xy[0].as_f64().unwrap() - 228.0, xy[1].as_f64().unwrap() - 234.5]
            }).collect()
        });
        let rock = Body::kinematic_convex(
            (815.0, 1030.0),
            Arc::new(ConvexFixtures::from_pixels(rock_fixtures, 0.0)),
        );

        // Reference points from the actual p2.js 0.7.0 bundled by Phaser 2.6.2.
        // Each row is (zero-based step, x, y, vx, vy, solid contact count).
        let cases = [
            ("platform", (530.0, 600.0), Body::kinematic_box((620.0, 880.0), 500.0, 40.0, 0.0), [
                (29, [530.0, 771.3570, 0.0, -25.8153], 1),
                (49, [530.0, 770.1052, 0.0, -0.0710], 1),
                (89, [530.0, 770.1019, 0.0, -0.0019], 1),
            ]),
            ("slope", (530.0, 600.0), Body::kinematic_box((620.0, 880.0), 500.0, 40.0, -20.0_f64.to_radians()), [
                (29, [520.8356, 802.1110, -282.9131, 47.5952], 1),
                (59, [381.8414, 849.7318, -286.1616, 104.1444], 1),
                (89, [238.7544, 993.8200, -263.0864, -71.5467], 0),
            ]),
            ("rock", (542.0, 990.0), rock, [
                (19, [374.8045, 990.1721, -373.8215, -0.1337], 1),
                (59, [127.9310, 990.1738, -369.9996, -0.0949], 1),
                (89, [95.5961, 990.1617, -0.0023, -0.0075], 1),
            ]),
        ];

        for (name, start, body, samples) in cases {
            let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
            let player = world.add(Body::dynamic_circle(start, 90.0, 1.0));
            let solid = world.add(body);
            for step in 0..90 {
                if name == "rock" {
                    world.bodies[player].set_velocity_x_px(0.0);
                    world.bodies[solid].set_velocity_x_px(if step < 65 { -370.0 } else { 0.0 });
                }
                world.step(1.0 / 60.0, &mut |_, _| true);
                if let Some((_, expected, contact_count)) = samples.iter().find(|row| row.0 == step) {
                    let (x, y) = world.bodies[player].position_px();
                    let (vx, vy) = world.bodies[player].velocity_px();
                    let actual = [x, y, vx, vy];
                    for (field, (&actual, &expected)) in actual.iter().zip(expected).enumerate() {
                        assert!((actual - expected).abs() < 0.1,
                            "{name} step {step}, field {field}: expected {expected}, got {actual}");
                    }
                    assert_eq!(world.contacts.iter().filter(|c| c.body_a == solid || c.body_b == solid).count(),
                        *contact_count, "{name} step {step}");
                }
            }
        }
    }
}


// p2.convexConvex: choose the least-penetrating axis and test the two
// incident vertices against the reference edge and its two neighbors.
fn convex_contacts(a: BodyId, b: BodyId, pos_a: V2, pos_b: V2, vertices_a: &[V2], vertices_b: &[V2], contacts: &mut Vec<Contact>) {
    let edge_normal = |vertices: &[V2], edge: usize| {
        rotate90cw(unit(sub(vertices[(edge + 1) % vertices.len()], vertices[edge])))
    };
    let project = |vertices: &[V2], axis: V2| {
        vertices.iter().map(|&v| dot(v, axis)).fold(
            (f64::INFINITY, f64::NEG_INFINITY),
            |(lo, hi), value| (lo.min(value), hi.max(value)),
        )
    };
    let mut best = f64::NEG_INFINITY;
    let mut separating_axis = [0.0; 2];
    for vertices in [vertices_a, vertices_b] {
        for edge in 0..vertices.len() {
            let axis = edge_normal(vertices, edge);
            let (lo_a, hi_a) = project(vertices_a, axis);
            let (lo_b, hi_b) = project(vertices_b, axis);
            let gap = (lo_a - hi_b).max(lo_b - hi_a);
            if gap > 0.0 { return; }
            if gap > best {
                best = gap;
                separating_axis = axis;
            }
        }
    }
    if dot(separating_axis, sub(pos_b, pos_a)) > 0.0 {
        separating_axis = scale(separating_axis, -1.0);
    }
    let closest = |vertices: &[V2], axis: V2| {
        (0..vertices.len()).max_by(|&i, &j| {
            dot(edge_normal(vertices, i), axis).total_cmp(&dot(edge_normal(vertices, j), axis))
        }).unwrap()
    };
    let edge_a = closest(vertices_a, scale(separating_axis, -1.0));
    let edge_b = closest(vertices_b, separating_axis);
    for (a, b, pos_a, pos_b, va, vb, edge_a, edge_b) in [
        (b, a, pos_b, pos_a, vertices_b, vertices_a, edge_b, edge_a),
        (a, b, pos_a, pos_b, vertices_a, vertices_b, edge_a, edge_b),
    ] {
        for incident in edge_b..edge_b + 2 {
            let point = vb[incident % vb.len()];
            let inside = [va.len() + edge_a - 1, edge_a, edge_a + 1].iter().all(|&edge| {
                let edge = edge % va.len();
                dot(edge_normal(va, edge), sub(point, va[edge])) <= 0.0
            });
            if inside {
                let normal = edge_normal(va, edge_a);
                let depth = dot(normal, sub(point, va[edge_a]));
                contacts.push(Contact {
                    friction_group: usize::MAX,
                    body_a: a, body_b: b, normal_a: normal,
                    point_a: sub(sub(point, scale(normal, depth)), pos_a),
                    point_b: sub(point, pos_b),
                });
            }
        }
    }
}
