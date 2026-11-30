# Velocity and physics

The game has no working velocity native that Mangrove knows of. Native `0x143c157c0`, once taken for
SET_ENTITY_VELOCITY, only stores a position override in a request component. The only code that reads that
override is the position getter `0x1441178a0`. Mangrove writes velocity into memory instead.

## The physics instance

A car, ped or other entity whose physics is awake has an instance object at `[node + 0x20]`, with vtable
`0x146622660`:

| Offset | What |
|---|---|
| `+0x90` | right vector |
| `+0xa0` | forward vector |
| `+0xb0` | up vector |
| `+0xc0` | position, relative to the sector |
| `+0xd0` | linear velocity (x, y, z) |
| `+0xe0` | angular velocity |

Physics reads `+0xd0` back. Writing it moves the entity: an upward 8 m/s held for 0.4 s lifted a traffic car
by 6 m. `game::hold_velocity(node, v, hold)` writes it every 4 ms for the hold time.
`game::instance_forward(node)` gives the forward vector.

## Sleeping and held vehicles

A vehicle that stands still, a freshly spawned one, and one teleported into the air have no instance
(`[node + 0x20]` is 0). A plane lifted into the air hangs there until the player's first input; that input
wakes the physics. Writing velocity does nothing then: neither the request natives nor column 6 of the vehicle
table wake it. Column 6 (`0x14abbdfd0`, stride `0xa0`) holds the motion of every vehicle, physics or not:
position at `+0x40`, velocity at `+0x50`.

So BOOST needs a moving vehicle. The plane's start speed waits for the instance: after the lift, a thread
watches the plane for 30 s and holds 75 m/s as soon as the first input wakes it.

## What uses it

- VEHICLES: BOOST, BIG BOOST, STOP DEAD.
- The planes' start speed: 75 m/s for 3 s after the lift.
- HORN BOOST: +1.5 m/s per 50 ms while E or the left stick is held, up to 80 m/s.
- HITS LAUNCH TARGETS: cars and peds within 4 m of a car faster than 5 m/s are pushed away at 30 m/s and up
  at 12 m/s.
- People are not driven by physics while they walk or run: their instance is gone then (`[node + 0x20]` is 0) and
  the animation moves them; position steps are pulled back. SUPER RUN and FAST SWIM stay SOON for that reason.
