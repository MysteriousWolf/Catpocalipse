# Anatomy, movement and fur: what is based on what

The cat and the dogs live in `crates/catbody`: skeleton, muscles, baked body, animator. Dogs have [their own part](#dogs) below. The fur is drawn by `crates/catfur`.

## Published, and read for this version

According to PubMed. "Full text" or "abstract" says how much was read.

| Used for | What it says | Source |
|---|---|---|
| When a walk becomes a trot; hip height; stalking crouch | Walk to trot at about 1 m/s (Froude number 0.5). Cats walk on more flexed limbs than long-distance walkers. Crouched walking has evenly spaced footfalls, about 25 % apart, and recovers little energy (17.6 ± 11.3 %) | Bishop et al. 2008, full text, [10.1371/journal.pone.0003808](https://doi.org/10.1371/journal.pone.0003808) |
| Back bends in the gallop only | Lumbar movement is substantial in the gallop and half-bound, small in walk and trot | English 1980, abstract, [10.1002/jmor.1051650106](https://doi.org/10.1002/jmor.1051650106) |
| Shoulder blade slides and turns | Shoulder muscles move and rotate the scapula, which lengthens the step | English 1978, abstract, [10.1242/jeb.76.1.105](https://doi.org/10.1242/jeb.76.1.105) |
| Paw rolls over its toes | The toe joint extends steadily through stance and flexes quickly before lift-off | Trank & Smith 1996, abstract, [10.1152/jn.1996.75.2.678](https://doi.org/10.1152/jn.1996.75.2.678) |
| Slow walking | At 0.5–0.8 m/s over ground, steps are longer and diagonal support is favoured | Audet et al. 2026, abstract, [10.1152/jn.00240.2026](https://doi.org/10.1152/jn.00240.2026) |
| Head shape differs by breed | 69 pure-bred cats fall into round, triangular and wedge-shaped skulls. The abstract gives no sizes | Künzel, Breit & Oppel 2003, abstract, [10.1046/j.1439-0264.2003.00448.x](https://doi.org/10.1046/j.1439-0264.2003.00448.x) |
| Speeds of trot and gallop | Trot and gallop both seen at 2.25 m/s, gallop to 4 m/s; gallop at 2.1 m/s in the second paper | Smith et al. 1993, abstract, [10.1007/BF00230301](https://doi.org/10.1007/BF00230301); Hoy & Zernicke 1985, abstract, [10.1016/0021-9290(85)90044-2](https://doi.org/10.1016/0021-9290(85)90044-2) |

These set when and which way a part moves. No joint-angle curve was copied from any of them.
Goslow, Reinking & Stuart 1973 ([10.1002/jmor.1051410102](https://doi.org/10.1002/jmor.1051410102)) is the obvious source for hind-limb angles, but neither text nor abstract was available, so nothing here rests on it.

## Listed for the first version, not read again

| Used for | Source |
|---|---|
| Jumping: take-off velocity | Harris & Steudel 2002, [10.1242/jeb.205.24.3877](https://doi.org/10.1242/jeb.205.24.3877) |
| Tail as a balancing organ | Walker et al. 1998, [10.1016/s0166-4328(97)00101-0](https://doi.org/10.1016/s0166-4328(97)00101-0) |
| Righting reflex | Arabyan & Tsai 1998, [10.1007/s004220050488](https://doi.org/10.1007/s004220050488); O'Leary & Ravasio 1984, [10.1007/BF00317934](https://doi.org/10.1007/BF00317934) |
| Colonies, affiliation, scent | Crowell-Davis et al. 2004, [10.1016/j.jfms.2003.09.013](https://doi.org/10.1016/j.jfms.2003.09.013) |
| Slow blink as a friendly signal | Humphrey et al. 2020, [10.1038/s41598-020-73426-0](https://doi.org/10.1038/s41598-020-73426-0) |
| Tabby patterns | Lomax & Robinson 1988, [10.1093/oxfordjournals.jhered.a110438](https://doi.org/10.1093/oxfordjournals.jhered.a110438); Kaelin & Barsh 2010, [10.1111/j.1755-148X.2010.00723.x](https://doi.org/10.1111/j.1755-148X.2010.00723.x) |
| Shell fur | Lengyel et al. 2001, [Real-Time Fur over Arbitrary Surfaces](https://hhoppe.com/proj/fur/) |
| Hair shading | Kajiya & Kay 1989; Scheuermann 2004 |

For most of these only the abstract was read.

## Estimated

- **Bone lengths and joint positions** are proportional estimates, not values from a table. Boonsri et al. 2019 ([10.1007/s12565-019-00480-8](https://doi.org/10.1007/s12565-019-00480-8)) measured cat bones, but its tables were not available. All lengths are in `src/anatomy.rs`, so measured ones can replace them.
- **Head size, neck thickness, how far the shoulder blades rise and the slope of the rump** were set by eye. The search for a head-to-body ratio found no numbers that could be read.
- **Signs of feeling** (rhythm of kneading, length of a slow blink, licking speed, whisker and ear movement) were set by eye.
- **Vertebrae** (7 neck, 13 chest, 7 lumbar, sacrum as one bone, 20 tail) follow textbook anatomy; not checked against a source.
- **The pantograph rule** (thigh roughly parallel to the long foot bones) is a common simplification of the hind limb, not something measured here.
- **Muscle sizes, spring stiffness, damping, angle limits, stance share and stride length by speed** were tuned by eye and by the tests.
- **Kitten proportions** (head, eyes, leg and tail length by age) were tuned by eye. `age` is a slider from 0 to 1, not a number of weeks.
- **Face** (chin, whisker pads, brow, eye openings) and **ear thickness**, about 2.5 mm in the middle of the hollow, were set by eye. No measured cat faces or ears were used.
- **How evenly the nape shares the neck's bend** was tuned by the test for stretched skin.
- **8.2 m/s sprint** is a game speed, beyond the speeds in the papers above.

## How it is built

1. **Skeleton.** 70 bones, plus three soft ones: belly pouch and both flanks. The shoulder blade has no joint to the trunk; it slides on the ribs.
2. **Body.** Muscle and fat volumes are blended as distance fields over the skeleton, meshed, reduced to four levels of detail, and skinned. `cargo run --release -p catbody --features bake --bin bake` writes `assets/cat.bin` and `assets/skeleton.bin` in about 20 seconds. The proportions differ from the old game's, so `public/cat.bin` does not fit this skeleton.
3. **Weight.** Hips and shoulders each have a height and a speed. Gravity pulls them down, every standing leg pushes up according to its load. Steps, stairs and landings use this one mechanism. Landings are damped so that the body stops before the ground.
4. **Legs.** Each paw has its own clock and stays where it was put until it lifts. The hind limb is solved as a chain of three, the foreleg with a turning shoulder blade.
5. **Trunk and head.** The back bends in the gallop, hips and chest roll with the load, the neck keeps the head level.
6. **Tail.** 20 joints with bending stiffness and damping, pushed by the pelvis. No joint may turn faster than 12 rad/s.
7. **Flesh.** Each muscle thickens as it shortens, so that its volume stays roughly the same, tightens when its leg carries weight, and swings a little after a jolt. The belly pouch and flanks hang on springs.
8. **Growing up.** `Shape { age, build }` scales the bones of the one baked mesh while the game runs. `Shape::morph` adds the larger eyes and shorter muzzle.
9. **Signs of feeling.** `CatPose.signs` holds kneading, slow blink, whiskers, a held-in laugh, ear flick, ears back, looking away, looking at the floor, held breath, head bump, licking and leaning. Each is a level that can be switched like a lamp; the animator eases it in and out on top of any posture. Whiskers and tongue come out as `CatFrame.whiskers` and `CatFrame.tongue`, for the renderer to draw.
10. **Mouth.** The jaw is modelled open, so that lips and teeth are separate, and closed while the game runs. `CatRig` works out the closing angle from `plan::Face.lip`, the point where the lips meet, for each age and muzzle. Teeth are hidden in a relaxed mouth.
11. **Nape.** With the head down, the skin from between the shoulder blades to the skull shares the bend of eleven bones (`nape` in `src/bake/body.rs`). Skin that followed the lowest neck joints alone was pulled up into a jagged crest.
12. **Ears and eyes.** The hollow of the cat's ear is thinned after meshing by measuring the wall behind each point. `CatFrame.lids` is 0 shut, 1 open with a flat upper lid, and above 1 round: calm cats rest at 1.35, kittens at 1.6. Anger, hissing, a hit and, partly, crouching bring it down towards 1, which reads as a glare. Dogs stay at 1.
13. **Fur and coats.** Described in `crates/catfur`.

## Checked by tests

`cargo test --release -p catbody` plays 45 scenes and fails when a limit is broken. An adult at 60 frames a second:

| | Walk | Trot | Gallop | Worst scene |
|---|---|---|---|---|
| Standing paw slips | 1.0 mm | 4.2 mm | 1.7 mm | 5.3 mm, stairs |
| Fastest limb joint | 22 rad/s | 30 rad/s | 72 rad/s | 96 rad/s, sprint and hard stop |
| Fastest tail joint | 0.3 rad/s | 0.6 rad/s | 1.6 rad/s | 12 rad/s, sitting down and leaping |

At 144 frames a second paws slip up to 5.5 mm. One foreleg joint reaches 169 rad/s for a single frame on the stairs.
Every sign is also played on every posture, alone and all together: it must show, stay smooth, and wear off.

`tests/skin.rs` looks at the baked skin itself. Cats and dogs of many ages and shapes show no tooth in a relaxed mouth, seen from 21 directions, while a growl or a hiss bares them. In scenes with the head down, at most 4,000 mm² of a cat's neck skin and 500 mm² of a dog's is drawn out to three times its length. The middle value of the ear wall is between 1.4 and 3.2 mm.

Bones keep their length to within 3 mm and no paw joint goes below the ground. The adult is held to these limits at 60, 90 and 144 frames a second, and everything stays bounded from 15 to 144 and with uneven frames.

**Not tested:** whether it matches filmed cats. The movement was judged by eye from film strips.

## Dogs

A dog uses the same joint numbers and the same animator as the cat. Its bone lengths, muscles, skin, skull, teeth, ears, paws and habits are its own (`src/dog.rs`, `src/bake/dog.rs`, `src/plan.rs`).

### Read for the dogs

According to PubMed. "Full text" or "abstract" says how much was read.

| Used for | What it says | Source |
|---|---|---|
| Small dogs shake faster than big ones | Over 33 wet mammals, five dog breeds among them, shaking frequency falls with body mass to the power 0.22. Loose skin whips round and helps | Dickerson et al. 2012, abstract, [10.1098/rsif.2012.0429](https://doi.org/10.1098/rsif.2012.0429) |
| When a dog play-bows | Mostly after a pause in play, to start it again | Byosiere et al. 2016, abstract, [10.1016/j.beproc.2016.02.007](https://doi.org/10.1016/j.beproc.2016.02.007) |
| `wag_side`; low wag when submissive | Wags lean right for things a dog likes and left for things it backs away from. A low wag appeases. Systematic measurements of wagging are missing | Leonetti et al. 2024, full text, [10.1098/rsbl.2023.0407](https://doi.org/10.1098/rsbl.2023.0407) |
| Other dogs notice the side | Dogs seeing a left-leaning wag are more anxious | Siniscalchi et al. 2013, abstract, [10.1016/j.cub.2013.09.027](https://doi.org/10.1016/j.cub.2013.09.027) |
| Trot | Beagles of about 15 kg trot at 1.4 m/s; diagonal legs land together | Goldner et al. 2018, full text, [10.1186/s12917-018-1484-2](https://doi.org/10.1186/s12917-018-1484-2) |
| Knee folds most when sitting | Largest kneecap flexion was 92° in the sit, against 6 to 51° in the trot | Moore et al. 2016, abstract, [10.1186/s12917-016-0889-z](https://doi.org/10.1186/s12917-016-0889-z) |
| Straight, strut-like forelegs | In greyhounds muscles keep shoulder and elbow from folding, so the leg works as a strut | Williams et al. 2008, abstract, [10.1111/j.1469-7580.2008.00962.x](https://doi.org/10.1111/j.1469-7580.2008.00962.x) |
| Skulls differ a lot | 643 dog and wolf skulls; much of the variety is already there in early Holocene dogs | Evin et al. 2025, abstract, [10.1126/science.adt0995](https://doi.org/10.1126/science.adt0995) |

### Estimated for the dogs

- **All joint positions, bone lengths, muscle sizes and skull and ear shapes.** No table of dog bones was available. The three dogs are types, not breeds.
- **How often a tail wags and how often a wet dog shakes**, in beats a second. Only the trend with size comes from a paper.
- **How much stiffer the back is than a cat's**, and all heights and angles of sitting, lying, bowing, cowering, sniffing and rearing up.
- **Bark, growl, whine, panting and the bite lunge**: timing and body movement were set by eye.
- **Puppies** are the same mesh with other proportions; `age` is a slider, not weeks.

### Shape

`DogShape { age, build, leg, muzzle, skull, ears, ear_size, tail, curl, height }` bends one baked mesh (`assets/dog.bin`, 461 KiB) while the game runs. `terrier()` stands about 0.3 m at the shoulder blade, `mongrel()` 0.5 m, `guard()` 0.6 m; `from_seed` mixes others.

### Checked by tests

`tests/dogs.rs` plays 31 scenes with the three dogs and the fox (and the fox's pounce) at 60, 90 and 144 frames a second and with a puppy at 60, and nine mixed dogs at 15, 24 and 30. A standing paw slips at most 7 mm in the trot, 8 mm in fast scenes and 6 mm otherwise, in body millimetres (a dog 0.5 m tall is 1.74 times that). The limits are looser than the cat's for dropping into a play bow, for puppies, and for the terrier on 16 cm stairs, which reach to its elbow. Every signal is played on every posture and must show, stay smooth and wear off.

**Not tested:** whether it matches filmed dogs. That was judged by eye from film strips.

## The fox

`DogShape::fox()` is a red fox made from the dog's mesh: narrow muzzle, wide skull, big upright ears, thin legs, and a tail carried low and straight. It stands about 0.38 m at the shoulder blade. It moves with the dog's animator, so its trot is a light dog's trot. A separate `fox.bin` was not needed. Colours, the bushy tail and the slit pupils belong to the coat in `catfur`.

According to PubMed (abstracts read):

- Foxes hunting small animals jump high and come down on the prey from above, after standing very still and listening. Červený et al. 2011, [10.1098/rsbl.2010.1145](https://doi.org/10.1098/rsbl.2010.1145)
- They dive into snow at 2 to 4 m/s, and a narrow snout lowers the force. The scene `mousing` lands at 3.1 m/s downwards. Yuk et al. 2024, [10.1073/pnas.2321179121](https://doi.org/10.1073/pnas.2321179121)

**Estimated:** every proportion of the fox, its weight (about 6 kg is assumed and not used in the movement), and the timing of the pounce.

## Held poses

`crates/catbody/src/glamour.rs` describes nine poses for title screens and how to use them; `src/rig/glamour.rs` solves them. They are jokes on film posters, set by eye, with no source behind them.

- Limbs are solved from where the paws are, so a paw stays on its ball, kerb or bonnet for every size of animal.
- If the forelegs do not reach the ground, the chest comes down.
- The trunk rests on its lowest vertebra with an estimated depth of body below it. A soft belly is held above the surface.
- Between two poses the numbers are blended and the limbs solved again. No joint turns faster than 13 rad/s.

`tests/glamour.rs` holds every pose for nine seconds with eight animals (four cats, three dogs, the fox) on flat, arched and hollow ground and mirrored. It checks:

| What | Limit |
|---|---|
| Skin below the surface | 15 mm, mostly soft belly; the ordinary sit presses in 11 mm |
| Standing paws off the surface | 7 mm |
| Joint angles in degrees | shoulder 28 to 165, elbow 22 to 168, wrist from 25, hip 28 to 165, knee 20 to 165, ankle 28 to 170 |
| Neck, back, two neighbouring vertebrae | 115, 75 and 16 degrees |
| Skin drawn out to three times its length, skin inside out | 120 and 150 square centimetres |

The skin limits are loose: they catch a broken pose, not a fold. The ordinary sit of a cat has 43 and 59 square centimetres of such skin, and most poses stay near that. **All these limits are estimates.** Two studies measured the range of joints in [cats](https://doi.org/10.1186/1746-6148-8-10) and [Labradors](https://doi.org/10.2460/ajvr.2002.63.979), but only their abstracts were read and those give no angles.

## Looking at it

`cargo run --release -p catbody --example strip -- walk,gallop --view side,front --skeleton --out strip.png`. The scenes are in `src/demo.rs`, the options at the top of `examples/strip.rs`.

`cargo run --release -p catbody --example clip -- hunt --view side --out hunt.mp4` makes a 1280 x 720 film of a scene (needs ffmpeg). Add `--frames DIR` to keep the single frames, `--slow 4` for slow motion.

For dogs add `--dog terrier`, `mongrel`, `guard` or a number as seed; their scenes are in `src/demo/dogs.rs`.
