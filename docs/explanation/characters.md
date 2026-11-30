# Characters and the player switch

How Mangrove lets the player become another ped, and why it works the way it does.

## The player is a ped the game points at

The local player is whichever ped the player-ped slot holds. The game changes that slot itself when the story
switches between its protagonists; its script command for it takes a player index (0) and a ped handle. Mangrove
calls the same command with any live ped: the old ped stays in the world as an ordinary ped, the camera, the HUD
and the controls move to the new one.

The story keeps the inactive protagonist alive and parked at home. When the player leaves a protagonist for any
other ped, the game parks that protagonist too. So `BECOME LUCIA`, `BECOME JASON` and `BACK TO YOURSELF` move the
ped they switch to onto the spot where the player stood.

## Making a ped of a chosen model

A ped needs more than its model: its look is a set of wardrobe pieces (face, hair, body, clothes) whose
definitions stream per model. A plain "create ped" request with only the model streams nothing else, so for a
model whose pieces are not loaded the game either waits forever or fails inside the spawn.

The game has a second way: its character table maps character names to models, and the command that puts a
character in a vehicle seat streams that character's pieces first. Mangrove uses it with "no seat", which makes
the ped next to the vehicle, then switches to it. That is why the menu needs a vehicle within 250 m, and why only
models some character uses can be made (1987 of 2714, animals included).

## Kinds

Ped models carry a body-type hash. Hashing common animal words found the animal kinds (dog, bird, alligator,
tiger, bear, ...); the rest are people. The menu groups by kind; models have no names in the game data, so rows
show the kind and the model id.
