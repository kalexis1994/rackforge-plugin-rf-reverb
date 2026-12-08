# RF-Reverb

RF-Reverb is a stereo algorithmic reverb for RackForge. Six room geometries generate first-order reflections from source and receiver positions. An eight-line feedback network controls the late decay in three frequency bands.

## Factory presets

| Bank | Presets |
| --- | --- |
| Studios | Close Studio, Tracking Room, Live Room, Vocal Booth |
| Concert Halls | Warm Hall, Bright Hall, Orchestral Stage, Velvet Hall |
| Chambers | Recital Room, Wood Chamber, Stone Chapel |
| Large Spaces | Cathedral Nave |

Install the `.rfplugin` with the RackForge plugin manager. Open **PLAY → FX → RF-Reverb → Panel** to choose a preset or edit the return. RackForge Standard opens a new Concert Grand chain with Concert 275 and Warm Hall. The original three presets recall their original sound. Saved chains take precedence.

## Controls

| Control | Range | What it changes |
| --- | --- | --- |
| Mix | 0–100% | Blend from direct signal to reverb only. Set to 100% on an auxiliary return. |
| Pre-delay | 0–200 ms | Extra time before the early reflections and the tail. The direct signal stays in time. |
| Early Reflections | 0–150% | Level of the geometric reflections relative to the room design. |
| Late Reverb | 0–150% | Level of the diffuse tail. |
| Decay Scale | 25–300% | Scales all three decay times relative to the room geometry's tuning. |
| Bass Decay | 40–160% | Scales the low-band decay relative to Decay Scale. |
| Treble Decay | 40–160% | Scales the high-band decay relative to Decay Scale. |
| Low Cut | Off (0 Hz)–500 Hz | Removes bass from the return. |
| High Cut | 1–20 kHz | Rolls off the top of the return. The upper endpoint bypasses the filter, as do settings at or above Nyquist. |
| Stereo Width | 0–150% | Sets the wet stereo width. 0% collapses to mono and 100% preserves the room's width. |

Selecting a preset recalls all ten settings. Drag a slider or type an exact value beside it and press Enter. Use the chain's On/Off switch to bypass the effect.

## Build

Install a compatible Rust toolchain, the `wasm32-unknown-unknown` target and the RackForge `rackforge-store` utility. From the project root, run in PowerShell

```powershell
cargo test --locked
cargo build --locked --release --target wasm32-unknown-unknown
New-Item -ItemType Directory -Force artifacts | Out-Null
rackforge-store pack-wasm package target/wasm32-unknown-unknown/release/rf_reverb.wasm artifacts/RF-Reverb-0.2.0.rfplugin
```

Run `node tools/check-audio.mjs` after building to exercise the compiled audio component. Pass a previous component.wasm path as the first argument to check the original presets and saved sessions. The packer requires a new output path. The acoustics references and measurement method are in the [design notes (Spanish)](docs/investigacion-y-diseno.md).

## License

GNU GPL version 2 or later. [License](LICENSE) · [Notices](package/NOTICE.md)
