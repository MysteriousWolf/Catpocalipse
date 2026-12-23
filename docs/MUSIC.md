# Music

The crate `crates/catmusic` composes music while the game runs and plays it on its own synthesiser. There are no recordings and no other crates in it.
Nobody has listened to it yet. Everything below that says "measured" was measured on the sound data; whether it is any good needs ears.

## How the game uses it

```rust
let (mut music, control) = Music::new(48_000.0, seed, Quality::High, State::default());
music.fill(&mut buffer);            // audio callback: interleaved stereo, any length
control.intensity(0.8);             // game loop, any thread
control.stinger(Stinger::Victory);
```

| Input | Meaning | When it is heard |
|---|---|---|
| `style` | `Rock`, `Synthwave`, `Pop` | next bar leads out with a drum fill, the bar after starts a song in the new style and a related key |
| `intensity` 0..1 | how much is going on | layers fade over the next bar; a jump of more than 0.3 also moves to the build-up or back to the verse at the next 4-bar line |
| `danger` 0..1 | how close the dog is | above 0.2 a low pulse fades in; above 0.65 the next bar starts a chase, which ends at a 4-bar line once danger is under 0.45 |
| `mood` -1..1 | sad to happy | major or minor of the next song |
| `district` | id, brightness, dirt, echo | the last three glide at once; the id picks the family of songs from the next song on |
| `night` 0..1 | noon to midnight | darker and more echo at once; slower and more often minor from the next song |
| `leitmotif` | id of a clan or character, 0 for none | choruses, bridges and bells use that tune from the next section on; the `Leitmotif` stinger quotes it right away |
| `volume` 0..1 | | glides at once |
| `duck` 0..1 | steps back by up to 7 dB so that an important call is heard. Fed by `catsound` | down in about 50 ms, back in about half a second |
| `stinger` | `Found`, `Victory`, `Fail`, `Spotted`, `Meow`, `Leitmotif` | next beat, in the current key and chord |

Districts are not decided yet, so a district is a set of dials and not a name. An id without a hand-written tune gets one made up from the id, always the same. Hand-written ones are taught once at start: `music.teach(CLAN_ID, Motif::from_steps(&[(start, length, step), ...]))`, in sixteenths over two bars and scale steps from the home note.
The same seed and the same changes at the same moments give the same sound on the same build. Which notes are composed depends on whole numbers and simple arithmetic; the sound itself may differ in the last digits between browser and native.

## How it composes

- **Song:** intro, verse, build-up, chorus, verse, build-up, chorus, bridge, chorus, ending; then the next song. Low intensity gives a drifting section without drums instead. The last chorus of a pop song may go up a whole step. That is a joke, and it stays.
- **Chords:** loops of four. Choruses take a well-worn loop. Verses are walked from a table of what follows what, and the walk that is about one bit more surprising than the chorus wins.
- **Pads** move each voice as little as possible from chord to chord.
- **Tune:** two bars, mostly steps, leaps answered by a step back. A chorus is A A' A B: tune, tune with an open ending, tune, higher start that comes home.
- **Drums:** few syncopated kicks, backbeat, quiet ghost notes, a small fill every four bars and a big one before a change.
- **Human timing:** bell-shaped errors, spread 2.5 to 6 ms, centred on the beat. Synthwave sequences and drums are exact.

## What research it rests on

Read in full through PubMed Central:

| Finding | Used for |
|---|---|
| Senn and others 2018, 248 drum patterns: more syncopation and more notes raise groove a little; timing errors had no effect; liking and knowing the style matter about ten times more. [doi](https://doi.org/10.1371/journal.pone.0199604) | Style-typical patterns first; density grows with intensity |
| Witek and others 2014: medium syncopation makes people want to move the most. [doi](https://doi.org/10.1371/journal.pone.0094446) | One to three off-beat kicks per bar |
| Kilchenmann and Senn 2015: experts moved most to timing errors cut by 60 % (spread about 6 ms in funk), others did not care. It also reports a study where exact rock drums were liked best. [doi](https://doi.org/10.3389/fpsyg.2015.01232) | Errors of a few milliseconds, none for machines |
| Hamilton and Pearce 2024, chart melodies 1950 to 2022: 2.0 to 2.3 semitones between notes, 4 to 6 notes a bar, narrow range. [doi](https://doi.org/10.1038/s41598-024-64571-x) | Step sizes and note counts, checked by a test |
| Miles and others 2017: in top chart songs, verses are harmonically more surprising than the choruses after them. [doi](https://doi.org/10.3389/fnhum.2017.00263) | How verse and chorus chords are chosen |
| Warrell and others 2024, McGill Billboard chords: IV is the commonest chord into and out of I; signatures with bVII. [doi](https://doi.org/10.1098/rsif.2023.0647) | The table of chord changes. Its exact numbers are set by hand |
| Mauch and others 2015, 17 000 chart songs: gated reverb and drum machines mark the sound up to 1990; loud guitars and modal rock chords peak around 1985. [doi](https://doi.org/10.1098/rsos.150081) | The gated snare, bVII loops for rock |

Read as abstracts only, also through PubMed:

- Senn and others 2017: a fixed shift of the snare irritates experts more than natural variation. [doi](https://doi.org/10.3389/fpsyg.2017.01709) So the snare is never pushed or dragged on purpose.
- Wen and others 2026: in a VR game, music that grew tenser with the play deepened immersion; medium tension helped aim, too much hurt it. [doi](https://doi.org/10.1109/TVCG.2026.3679907) A reason not to leave danger at 1 for long.

The sites with the classic papers on synthesis and on rock harmony (Stanford CCRMA, DAFx, arXiv, the Rock Corpus) could not be reached from the machine this was written on. The methods below are standard, but they were written from general knowledge and checked by measuring, not copied from a paper that was open.

## How it sounds, technically

- **Oscillators:** sawtooth tables added up from sines, one per half octave, so that no harmonic lies above half the sample rate. Pulses are two sawtooths. Bells and electric piano are two-sine FM.
- **Filters:** four-pole ladder and two-pole state-variable filter, both solved without the one-sample feedback delay.
- **Strings:** a tuned delay loop with damping, pick position and pick hardness (extended Karplus-Strong).
- **Guitar amplifier:** two soft clipping stages at four times the sample rate (twice on phones), each averaged between samples to cut aliasing further, then a speaker cabinet made of five filters. Two separate guitarists left and right.
- **Meow:** a sawtooth through three moving mouth resonances, m-i-a-u. Used for `Meow`, `Fail` and the tune of every third pop song or so.
- **Drums:** skins played live; cymbals computed from up to 110 partials at start.
- **Rooms:** eight-line feedback delay network, a second one with a gate for the snare, tempo-synchronous echo, stereo chorus.
- **Mix:** the kick pushes pads and bass down for a moment; a look-ahead limiter keeps peaks under -1.5 dB.

## Measured

- Loudness at intensity 0.7: about -16 LUFS, single songs from -14.6 to -16.5 in 15 songs. Phone quality is 1 to 2 dB quieter. Intensity from 0 to 1 spans roughly 8 dB.
- Unwanted tones from aliasing: sawtooth below -62 dB, whole synth voices below -58 dB, guitar amplifier below -60 dB (phone: below -50 dB).
- Strings within 3 cents. Kicks on the grid. No allocation in `fill`. Each of these has a test.

Time as a share of one core of a 2.1 GHz server processor that was busy with other builds, so it is rather too high than too low; music at intensity 0.9:

| | Native, median | WebAssembly in Node, median | 99 of 100 blocks of 128 frames |
|---|---|---|---|
| High | 3 to 4 % | 4 to 7 % (rock up to 10 % with the size-optimised `web` profile) | under 17 % |
| Low | about 2 % | 3 to 5 % | under 9 % |

Not measured: a real phone, a real browser. Start takes 120 to 190 ms in WebAssembly, so call `Music::new` while loading.

## Tools

    cargo run -p catmusic --release --example demo -- /tmp/music 48 7     # WAV files and numbers
    cargo run -p catmusic --example sheet -- rock 0.7 3                   # reads out the notes
    cargo run -p catmusic --release --example stems -- 0.7                # loudness and spectrum per layer
    cargo run -p catmusic --release --example speed                       # time per layer

The mixing desk is the table `MIX` in `src/engine.rs`, the sounds are in `patch` right above it.

## Weak spots

- Nobody has heard it. Expect the balance, the guitar and the meow to need changes first.
- No singing, so the tune carries everything; tunes are correct but not all memorable. The important leitmotifs should be written by hand (`teach`); none are yet.
- Only 4/4, one key per section, no guitar solo.
