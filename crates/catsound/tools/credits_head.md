# Sound sources

Every sound in this folder is cut from a real recording on Wikimedia Commons. The licence and author of each were read from the file's own page there on 23 December 2026. Only CC0, public domain and CC BY recordings are used.

**What was changed:** each part was cut out, mixed to one channel at 32 kHz, freed from rumble below the animal's voice, faded at both ends, matched in loudness and saved as Ogg Vorbis. "Noise reduced" means the background was also turned down. While playing, the game changes pitch, length, body size, brightness and roughness.

**Not in this folder:** blows, landings, breaking things, car horns, eating, mice, pigeons, wind and waves are not recordings. The program works them out itself, in `crates/catsound/src/made.rs`, so they need no credit.

This file, the sounds and `crates/catsound/src/clips.rs` are written by `crates/catsound/tools/mksound.py`.
