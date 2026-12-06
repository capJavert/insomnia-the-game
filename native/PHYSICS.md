# Physics port spec

The web build uses Phaser **2.6.2** (resolved by `package-lock.json`; `package.json`
only says `^2.4.1`) with its bundled **p2.js 0.7.0**. The native port reimplements
the subset of p2 the game actually uses, with the same algorithm and constants,
rather than tuning a different engine until it "feels" similar.

Sources read: `src/` (Main.js, Player.js, Material.js, Sprite.js), Phaser
`v2.6.2` `src/physics/p2/{World,Body,p2}.js`. Values marked *live* were read from
the running web build in Chrome.

## Units and stepping

- 20 px = 1 m. Phaser flips y: `pxmi(v) = -0.05 * v`, `mpxi(v) = -20 * v`.
- `world.step(1/60)` once per game frame (`useElapsedTime = false`): fixed step,
  no accumulator. On web, slower frame rates run physics in slow motion; we step
  1/60 per frame at 60 fps.
- Gravity `p2.gravity.y = 1800` px/s² → `[0, -90]` m/s² (*live*).

## Step order (`World.internalStep`)

1. Gravity: `force += mass * g` for awake dynamic bodies.
2. Damping (dynamic): `v *= (1 - damping)^dt`, `w *= (1 - angularDamping)^dt`.
3. Broadphase (AABB pairs), then the `postBroadphase` event. Phaser calls
   `Main.handleContact(body1, body2)` here; returning `false` drops the pair
   before any exact test. So orb/fiend/checkpoint/pond/trigger logic runs on
   **AABB overlap**, and only pairs returning `true` get collision response.
4. Narrowphase per shape pair (collision group/mask checked), creating contact
   equations and one friction equation per contact.
5. Gauss-Seidel solver, 10 iterations, tolerance 1e-7, `frictionIterations = 0`.
   Velocity corrections are applied to bodies after the iterations.
6. Integrate (symplectic Euler): `v += force * invMass * dt`, `x += v * dt`;
   angles only if not `fixedRotation`. Kinematic bodies move by their velocity.
7. Forces zeroed. No sleeping: `sleepMode` is 1, p2's `NO_SLEEPING` (*live*).

Phaser calls the `postBroadphase` callback only when **both** bodies belong to
Phaser sprites, so pairs with the world-bound planes are never filtered.

Narrowphase contacts stay in the list until the next step, so game code running
before a step (Player.update's `checkIfCanJump`) sees the previous step's
contacts. Right after a jump she still counts as grounded for one update.

## Equations (SPOOK)

For stiffness `k`, relaxation `d`, step `h`:
`a = 4 / (h (1 + 4d))`, `b = 4d / (1 + 4d)`, `eps = 4 / (h² k (1 + 4d))`.

- Contact: `G = [-n, -(ri×n), n, rj×n]`,
  `B = -a * (n·(xj + rj - xi - ri) + skin) - b * GW - h * GiMf`, impulse ≥ 0.
  Restitution is 0, so the first-impact branch is never used.
- Friction: tangent `t = rotate90cw(n)`, `B = -b * GW - h * GiMf`, impulse clamped
  to `±slipForce * h`, `slipForce = friction * |g| * reducedMass`
  (reduced mass = the dynamic body's mass when the other is static/kinematic).
- Iteration: `Δλ = invC * (B - GWλ - eps * λ)`, `invC = 1 / (GiMGt + eps)`,
  clamped to `[min, max] * h`.

## Contact material

Every pair uses p2's **default** contact material (*live*): friction 0.3,
restitution 0, stiffness 1e6, relaxation 4, frictionStiffness 1e6,
frictionRelaxation 4, surfaceVelocity 0, contactSkinSize 0.005 m (the
contact material's default, which runNarrowphase copies over the narrowphase's
own 0.01).

`Material.setProperties` switches on `this.name`, which is never assigned, so
none of the per-object materials (rock, spikes, trap, obstacle) apply, and the
values Player.js writes onto its `p2.Material` are ignored by p2. The port copies
the behaviour, not those unused numbers.

## World bounds

`game.world.setBounds(-1024, 0, width + 1024, height)` before P2 starts, so four
static planes (*live*): left x = -1024 (normal +x), right x = 1920 (normal -x),
top y = 0, bottom y = 1080 (normal up).

## Player body (Player.js)

- Dynamic, mass 1, circle radius 90 px (4.5 m), `fixedRotation`, damping 0.1
  (p2 default), angularDamping 1. Spawn (150, 985).
- Sprite = body position + `body.offset` (Phaser 2.6.2 `postUpdate`). Offset is
  (0, 10), or (0, -50) while falling. At rest the body sits at y 990.1 and the
  sprite at 1000.1 (*live*).
- Ground check `checkIfCanJump`: any contact equation involving the player whose
  normal, oriented away from the other body, has `dot(n, +y_p2) > 0.5`.
- Each frame before stepping (Phaser updates the state, then steps the world):
  - `modifier` = 0.4 during pond boost, else 1.1 in the air, 0.9 on the ground.
  - `velocity.x = 0`, then left: `moveLeft(400 / modifier)` if x > 200, else the
    world scrolls (if progress > checkpoint); right: `moveRight(400 / modifier)`
    if `640 > x + 98`, else the world scrolls (`speed = 400`, background tile
    `-= 4 / modifier`, progress += 1).
  - Jump: on ground and Up pressed, `velocity.y = 980 px/s` up, `jumping = true`.
  - Falling: airborne with downward speed > 250 px/s while jumping → "falling"
    animation and offset y -50; on landing the animation stops, offset back to 10.
- `getSpeed()` (world scroll speed for level objects) = `-speed / modifier`.

## Out of scope for the player step, needed in phase 3

Circle–convex (rocks from rock-physics.json, rotated platform boxes, spikes,
pond, obstacles) and circle–circle narrowphase, kinematic level objects moving
at `getSpeed()`, the Trap's dynamic body, and the `postBroadphase` filter.

## Validation

Chrome traces of the web build (body position/velocity per physics step) for:
settling from spawn, standing, walking left/right, a jump from rest, and a
jump while moving, compared against scripted `--input` runs of the port.
