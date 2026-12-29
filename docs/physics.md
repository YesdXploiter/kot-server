# How the thief and the traps move

How things move in the 2.85 game. The model is the `sim` folder. It was compared with the game itself: hundreds of random runs end the same way there and here, and the thief's path matches to within
thousandths. The hopblob, the spider's paw and the way crystals are collected were checked on a phone.

The unit is 1/128 of a cell, the step is 0.0167 seconds. There is no randomness: the same taps always end the same way.

## The thief
- The body is a circle of 13.34 and four segments on the sides reaching 2 units further: with them the thief feels for support. A trap kills if it touches both the circle and a segment.
- Runs at 220 per second, 200 in flight. Gravity 1500. The push off the ground is 522, off a wall 570. The thief always starts running right; only a wall jump changes direction.
- Slides along a wall no faster than 100 in either direction, but nothing holds the thief for the first 0.3 seconds after a jump.
- A tap waits 0.2 seconds for a jump to become possible. A second tap during that time is not lost, but two jumps in one step never happen.
- The chest catches from 40 units, a crystal is collected if it is within 12 units of the edge of the circle.
- The position is stored with the precision of `f32` meters, and the engine remembers the force pressing the thief against a wall until the next step. A small thing, but without it the paths diverge after a minute of running.

## Traps
| Trap | How it moves | How it harms |
|---|---|---|
| Saw | stands still | circle 14 |
| Red guard | back and forth, the way takes (length / 200) seconds, smooth acceleration and braking | circle 14 |
| Blue guard | in a circle, 2.34 radians per second; the game's sine is approximate | circle 14 |
| Cannon | first shot after 0.17 seconds, then every 1.7 | bullet 3, flies at 200 per second to a wall |
| Homing cannon | shoots at the same times at where the thief is at the moment of the shot. The angle is computed roughly, so it misses by 1-4 degrees | the same bullet |
| Ricochet | 250 per second, every fourth hit turns it back and it repeats the path | ball 15 |
| Seeker Bird | flies towards the thief, acceleration 1000, no faster than 180, slows down against walls and traps | circle 5 |
| Lil' Scorcher | once in 3.1 seconds the flame grows for 1.4 seconds and burns for 0.2 more | a strip up to 224 from the trap, up to the first wall |
| Roaster | stands still, even inside a wall | kills whoever touches something for 1.8 seconds in a row; a jump resets the count |
| Warder | moves evenly, 64 per second, even through walls, and shoots once a second | bullet, as from the cannon |
| Bloodhound | sits on the floor, a wall or the ceiling. When the thief is on the same surface, it winds up for 0.2 seconds and drives at the thief, 450 per second | circle 20 and its base |
| Electro Cannon | once in 1.7 seconds a beam to a wall for 0.2 seconds | the beam and a circle of 25 around it |
| Spider | a web around it: inside, the thief is twice as slow | whoever stays in it for 5.8 seconds in a row is grabbed by the paw |
| Hopblob | jumps 140 once a second, turns around at a wall | square 27 |

## Room parts
They exist in rare dungeons, kill nobody, and the owner can move them but not remove them.

- Gravity switch: touch it within 40 units and the floor is the ceiling until the end of the attempt.
- Platform, 148 by 6. It holds only those who are above it; from below and from the side the thief flies right through. If on the way up the thief barely rose above it, the game
  puts the thief on the 64-unit grid and stops. While the thief flies up, the floor is not felt: if the thief stays pressed to the platform like that, then even standing
  on it the thief cannot jump. For bullets, the ball and the bird it is an ordinary wall; fire and the beam pass through it.
- Trampoline: the same kind of platform, but a jump from it is 813 instead of 522.

A cannon, homing cannon, ricochet, flame, Electro Cannon, Bloodhound or hopblob standing inside a wall is switched off.

## What the editor allows
The rules are taken from the game's code (`impossible` in `sim/src/lib.rs`). It counts in half-cells of 64 units. An item placed wrong turns red, and the
dungeon cannot be saved.

- "The trap is too close to the door!": four by four half-cells around it are free. The ricochet also cannot use the place to the right of this square, in the
  second row from the top, and the blue guard cannot use the two middle ones right under it.
- "The trap is too close to the totem!": the two by two half-cells where it is drawn are free.
- The switch takes two by two, and for it these same places are wider by a half-cell.
- The Bloodhound hangs only on a wall. There are no walls where the door, the chest and the switch stand, or right under a platform.
- The end of a red guard's way and the middle of a blue guard's circle are not checked against the door and the chest.

The single-player levels are older than this rule: in ten out of 112 the traps stand closer.

## How to check again
`cargo test` checks the model against runs with a known outcome: `sim/tests/original.jsonl` has random runs judged by the game, and `sim/tests/phone.jsonl` has recordings from a phone.
