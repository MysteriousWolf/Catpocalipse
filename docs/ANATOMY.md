# Anatomy, movement and fur: what is based on what

## Measured or published

| Used for | Source |
|---|---|
| Hindlimb joint behaviour across gaits | Goslow, Reinking & Stuart 1973, [10.1002/jmor.1051410102](https://doi.org/10.1002/jmor.1051410102) |
| Scapula rotates and slides on the ribcage | English 1978, [10.1002/jmor.1051560209](https://doi.org/10.1002/jmor.1051560209) |
| Lumbar spine flexes in the gallop, barely in the walk and trot | English 1980, [10.1002/jmor.1051650106](https://doi.org/10.1002/jmor.1051650106) |
| Stalking crouch and footfall pattern | Bishop et al. 2008, [10.1371/journal.pone.0003808](https://doi.org/10.1371/journal.pone.0003808) |
| Jumping: take-off velocity | Harris & Steudel 2002, [10.1242/jeb.205.24.3877](https://doi.org/10.1242/jeb.205.24.3877) |
| Tail as a balancing organ | Walker et al. 1998, [10.1016/s0166-4328(97)00101-0](https://doi.org/10.1016/s0166-4328(97)00101-0) |
| Righting reflex | Arabyan & Tsai 1998, [10.1007/s004220050488](https://doi.org/10.1007/s004220050488); O'Leary & Ravasio 1984, [10.1007/BF00317934](https://doi.org/10.1007/BF00317934) |
| Colonies, affiliation, scent | Crowell-Davis et al. 2004, [10.1016/j.jfms.2003.09.013](https://doi.org/10.1016/j.jfms.2003.09.013) |
| Slow blink as a friendly signal | Humphrey et al. 2020, [10.1038/s41598-020-73426-0](https://doi.org/10.1038/s41598-020-73426-0) |
| Tabby patterns | Lomax & Robinson 1988, [10.1093/oxfordjournals.jhered.a110438](https://doi.org/10.1093/oxfordjournals.jhered.a110438); Kaelin & Barsh 2010, [10.1111/j.1755-148X.2010.00723.x](https://doi.org/10.1111/j.1755-148X.2010.00723.x) |
| Shell fur | Lengyel et al. 2001, [Real-Time Fur over Arbitrary Surfaces](https://hhoppe.com/proj/fur/) |
| Hair shading | Kajiya & Kay 1989; Scheuermann 2004 |

The papers were found through PubMed. For most of them only the abstract was read, so they set how a part moves, not exact curves.

## Estimated

- **Bone lengths and joint positions are proportional estimates**, not values from a morphometric table. Boonsri et al. 2019 ([10.1007/s12565-019-00480-8](https://doi.org/10.1007/s12565-019-00480-8)) measured cat bones, but its tables were not available. The rig lives in one file, `src/cat/anatomy.ts`, so measured lengths can replace the estimates.
- The vertebral count (C7 T13 L7 S3, 20 caudal) is standard textbook anatomy and was not checked against a cited source. The sacrum is one bone in the rig.
- Muscle volumes, fur length by region and spring constants were tuned by eye.

## How it is built

1. **Skeleton.** 70 bones. The scapula has no bony joint to the trunk and slides on the ribcage.
2. **Body.** Muscle and fat volumes are blended as signed distance fields over the skeleton, meshed, simplified to four levels of detail, and skinned.
3. **Animation.** Nothing is keyframed. Gaits are footfall timings, limbs are solved to paws locked to the ground, and the spine, scapulae and tail follow.
4. **Fur.** Shells for the undercoat, individual ribbons for guard hairs and whiskers. Each bone carries a damped spring that drags the fur when the cat accelerates. Hackles rise with fear, rain mats the coat, and scars part it.
5. **Coats.** A seed picks simplified alleles (orange, agouti, dilute, tabby, white spotting, colourpoint, long hair) and the shader turns them into colour.
