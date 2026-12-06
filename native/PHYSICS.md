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
- Phaser calls `world.step(1/60)` once per logic update (`useElapsedTime = false`).
  Its default loop allows at most one update per rendered frame, so it can fall
  behind below 60 FPS.
- The native loop schedules 60 updates per second independently of rendering.
  Frames may run zero or several fixed physics steps. After a stall the loop
  catches up by at most 100 ms of elapsed time per frame.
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

## Rocks and platforms

- Rocks use both convex fixtures from `objects/rock-physics.json`, with the
  PhysicsEditor coordinates centered on the 456×469 sprite as in Phaser's
  `Body.loadPolygon`. Each fixture can contribute a contact.
- Platforms use the same circle–convex test with the four p2 box vertices.
  `Bitmap.render` lifts the body center by half its height and then rotates
  the body and sprite together.
- The x-axis sweep orders overlapping pairs by the AABB lower bound, as in
  p2's SAP broadphase. The exact test tries an edge contact first and falls
  back to the first vertex inside the circle.
- Both objects are kinematic. `Main.update` sets their x velocity from the
  player's previous `getSpeed()` before updating the player and stepping p2.

## Orb pickups

Orbs scroll with the other objects and bob in half-second intervals at 10 px/s.
`Main.handleContact` queues a pickup when the player's AABB overlaps an orb's
20 px-radius body and the player can interact. It rejects the pair before
narrowphase, even if the circles would touch. The next update removes the orb
from the broadphase and render list, plays the pickup sound, and awards one orb
and up to one life. Circle–circle physics remains for later slices.

## Checkpoints and ground fiends

- Checkpoints are invisible 10 px-wide boxes covering the height of the level.
  Their AABB overlap records the player's scroll progress and allows a stunned
  player to recover. Advancing to a checkpoint clears objects already off the
  left edge. Only the final marker also allows a physical response and completes
  the level, as in `Main.handleContact`.
- Ground fiends use a kinematic circle with radius `160 × scale` px. The
  broadphase queues at most one hit per player per step and skips physical
  contact. On the next update the shadow shows its high or low attack pose,
  takes one life, and starts its one-second cooldown.
- The player hides and scrolls the level backward while stunned. Checkpoints
  still interact during this rewind. At zero lives the level restarts.
- Flying fiends use the level data's Y as a screen coordinate, as measured in
  the deployed web game. The checked-in web constructor instead subtracts it
  from the game height. The Level 1 flyers spawn at Y 100, 100, 200 and 150.
  They hover at 50 px/s in one-second intervals and start their dive
  at 570 px/s down and left, then fly horizontally at 1425 px/s once their
  sprite reaches the low-flight threshold. A flying fiend can damage the player
  once on broadphase overlap and fades over half a second after the hit.
## Traps

- Traps use the 222×41 px sprite as their box and spawn half its height above
  the level coordinate. They become dynamic (mass 1) when in view and kinematic
  (mass 4) off screen, as in `Trap.update`.
- Holding Interact during player AABB overlap starts following. Left moves the
  trap at −400 px/s above x=200. Right moves it at 400 px/s while its left edge
  is below x=640. Releasing Interact stops following; level scrolling resumes.
- Trap/ground-fiend AABB overlap disables the hand's shape and fades its low
  attack pose over half a second. The trap remains usable.
- Dynamic boxes add angular contact terms, rotated bounds, convex–plane and
  convex–convex contacts. Each contact manifold shares one averaged friction row.
- Live web settling check at step 120: trap center y=1059.6007538 px.
  Tests also cover landing on a platform and moving a trap into a hand.

## Validation

The player test replays the web traces for settling, walking in both directions,
a standing jump, and a moving jump. The solid contact test compares sampled
positions, velocities, and contact counts against the bundled p2.js for a flat
landing, a slide down a rotated platform, and contact with a moving rock while
standing on the floor.


## Spikes and trap hint

Spikes use a centered 391×244 px sprite and a box with 80% of the sprite's
height. Main.handleContact suppresses physical contact and queues damage on
player AABB overlap. Stunned players pass through them during recovery.

The Level 1 trap checkpoint shows “Hold <A> and Move” on desktop or
“Hold <Square> and Move” on Vita. The hint is centered at the player's x
coordinate, 300 px above the checkpoint's level coordinate, for five seconds.


## Ponds

Ponds use a 250×400 px kinematic box, centered half the sprite height above the
level coordinate. Main.handleContact suppresses physical contact. When the
player overlaps the box below sprite y=780, it sets upward velocity to
1380 px/s during broadphase, after damping and before integration. The boost
animation and sound (volume 0.6) start immediately. The movement modifier is
0.4 while boosted and resets on ground contact. Each boosted player update
also schedules the web's four-second endPondBoost timer. Pending timers survive
landing, so a deadline from an earlier boost can end a later one.

The sprite pulses between alpha 1 and 0.8 every half second. Each pond has ten
5×10 px cyan particles emitted across 200 px. They rise at randomized speeds
up to 2000 px/s for 200 ms, then return to the floor and recycle, following the
web emitter. Particle updates begin when the intro starts fading.


## Puzzle blocks

Seven 250×600 px kinematic blocks retain the web level coordinates, with their
centers raised by half the sprite height. Hold Interact on player AABB overlap
to select a single block. It follows Left / Right at 400 px/s with the same
screen limits as the trap. Unselected blocks follow world scrolling.

The web's `touchingDown` uses sprite y > 1000, rather than a physics ground
contact. At that height the callback suppresses player/block collision, allowing
dragging. Above it the block is solid, allowing the player to land and jump on
it. Block/block pairs are filtered by the puzzle collision group.

The three block checkpoints show a five-second instruction with A on desktop
or Square on Vita, using the same display behavior as the trap hint.


## Recovery, cooldown and transitions

Player damage is queued independently of enemy animation and audio. Ground
fiend attack cooldown suppresses the repeated pose/sound, while a recovered
player can still take another hit. Player.update consumes the queued damage
once. Main checks defeat on the next update, matching the web's order.

Stun preserves horizontal velocity and scroll speed on entry. Rewinding
subtracts three progress units per update without clamping at zero. Recovery
waits for checkpoint overlap and retains the rewind speed through the revive
tick, then normal movement resets it on the following tick.

Material.setProperties sets angular damping to 1 even though its material-name
switch never applies. Dynamic traps use that value before integration.

During menu, defeat and completion fades, player control stops while object
updates, timers, weather and physics keep running beneath the overlay.
