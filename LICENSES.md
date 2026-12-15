# Licensing

This file is a short index. The full texts are next to it.

| Part | Licence | Where |
| --- | --- | --- |
| Application source code | MIT | `LICENSE` |
| Rain on Leaves recording | CC BY 4.0 | `ASSET_LICENSES.md` |
| Inter typeface | SIL OFL 1.1 | `assets/fonts/Inter-OFL.txt` |
| Light Rain, Brown Noise, chimes, icon | MIT (generated here) | `ASSET_LICENSES.md` |

## Code

Copyright (c) 2026 Ambient Pomodoro contributors. The MIT licence lets you use,
change and ship the code, provided the copyright notice and permission notice
stay with it.

## Rain on Leaves

*Rain on leaves* by Gravity Sound, licensed under CC BY 4.0
(<https://creativecommons.org/licenses/by/4.0/>). Source:
<https://commons.wikimedia.org/wiki/File:Rain_on_leaves_(Gravity_Sound).wav>.

The original is 84 seconds, 44.1 kHz, 24-bit stereo. This project took a 12
second passage, mixed it to mono, applied gentle compression, and crossfaded the
loop ends over 0.6 s. Keep this credit if you redistribute the application or a
work that contains this file. The About page in the app shows the same credit.

If you would rather not use a CC BY recording, delete
`assets/audio/rain_on_leaves.wav`; the app then plays only Light Rain and Brown
Noise. Any 16-bit PCM WAV you drop in its place is decoded at start-up, so a CC0
recording works the same way.

## Inter

`assets/fonts/Inter-*.ttf` is Inter by Rasmus Andersson, used under the SIL Open
Font License 1.1. The full text is in `assets/fonts/Inter-OFL.txt`. The font
files are compiled into the executable with `include_bytes!`, so nothing is
installed system-wide.

## Generated material

Light Rain and Brown Noise are synthesised from noise, filters and droplets.
The four chimes are additive sine tones. Both are generated at the device sample
rate by this program and carry the MIT licence. The application icon is drawn in
code and contains no third-party artwork.

## Not included

Moodist (`moodist.mvze.net`) was a visual reference for the sound list only. No
Moodist files, code or artwork are used, and none were copied.
