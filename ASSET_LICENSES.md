# Asset licences

The application code is MIT (see `LICENSE`). Bundled assets keep their own
licences. This file lists every third-party asset, where it came from, and what
a redistribution must keep.

Summary:

| Asset | File | Creator | Licence | Redistribution |
| --- | --- | --- | --- | --- |
| Rain on Leaves recording | `assets/audio/rain_on_leaves.wav` | Gravity Sound | CC BY 4.0 | Yes, with attribution |
| Inter typeface (4 weights) | `assets/fonts/Inter-*.ttf` | Rasmus Andersson | SIL OFL 1.1 | Yes, under the OFL |
| Light Rain | generated at run time | this project | MIT | Yes |
| Brown Noise | generated at run time | this project | MIT | Yes |
| Four notification chimes | generated at run time | this project | MIT | Yes |
| Application icon | `assets/logo.png`, `assets/app-icon.ico` | this project | MIT | Yes |

No other images, sounds, fonts or code from a third party are included.

## Rain on Leaves

- **Title:** Rain on leaves
- **Creator:** Gravity Sound (<https://www.gravitysound.studio/>)
- **Source:** Wikimedia Commons, <https://commons.wikimedia.org/wiki/File:Rain_on_leaves_(Gravity_Sound).wav>
- **Licence:** Creative Commons Attribution 4.0 International (CC BY 4.0),
  <https://creativecommons.org/licenses/by/4.0/>
- **Original:** 84 seconds, 44.1 kHz, 24-bit stereo.
- **Changes made here:** a 12 second passage was taken, mixed to mono, gently
  compressed so the droplets sit at a usable level, and the loop ends were
  crossfaded over 0.6 s so it repeats without a click. It is stored as 16-bit
  PCM, 44.1 kHz, mono.
- **Attribution text to keep:**

  > "Rain on leaves" by Gravity Sound, licensed under CC BY 4.0. Source:
  > Wikimedia Commons. Edited: 12 second excerpt, mono, compressed, loop
  > crossfade.

CC BY 4.0 permits commercial and non-commercial redistribution when the creator
is credited, a licence link is given, and changes are indicated. The About page
in the app shows the credit, and `README.md` repeats it.

If you prefer not to ship a CC BY recording, delete
`assets/audio/rain_on_leaves.wav` and remove the `include_bytes!` line in
`src/audio/sample.rs`. The app then plays Light Rain and Brown Noise only.

## Inter typeface

- **Files:** `assets/fonts/Inter-Light.ttf`, `Inter-Regular.ttf`,
  `Inter-Medium.ttf`, `Inter-SemiBold.ttf`
- **Creator:** Rasmus Andersson (<https://rsms.me/inter/>)
- **Licence:** SIL Open Font License 1.1. Full text in
  `assets/fonts/Inter-OFL.txt`.
- **Use here:** the font files are compiled into the executable, not installed
  on the system. Redistribution is allowed under the OFL; the font files must
  keep their licence, and the reserved font name rule applies to modified
  versions. These files are unmodified.

## Generated sounds and icon

Light Rain, Brown Noise and the four chimes are produced by the code in
`src/audio/dsp.rs` at the audio device's sample rate. They are original works of
this project and carry the same MIT licence as the code.

The window and tray icon come from the logo asset in `assets/`, compiled in by
`src/platform/icon.rs`. It
contains no third-party artwork.

## Not included

The visual reference for the sound list came from Moodist
(`moodist.mvze.net`). No Moodist code, audio or artwork is used or copied; its
material is copyrighted and was not redistributed.
