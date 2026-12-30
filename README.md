# PC Controls

An [OpenDeck](https://github.com/nekename/OpenDeck) plugin for volume, audio devices and PC stats on Windows. I made it for my Mirabox N4 Pro.

## Actions

| Action | Goes on | What it does |
| --- | --- | --- |
| Master Volume, Microphone Volume | Knob | Turn for volume, press to mute |
| App | Key | Shows an app's volume, press to select it |
| Selected App Volume | Knob | Volume of the selected app |
| Device Selector | Key | Shows the current speakers or mic, press to open a page of devices |
| Audio Device | Key | Switches to that device, then goes back |
| Reading | Key | CPU, GPU, RAM, temps, power, FPS or anything else Afterburner reports |
| Graph | Key or knob | Graph of one or two stats |
| Frametime Graph | Knob | Put it on neighboring knobs for one wide graph |

Mute can be toggle, hold or latch (tap to toggle, hold to mute only while held).

For Device Selector, make a profile with your Audio Device keys and type its name in the selector's settings.

Stats need [MSI Afterburner](https://www.msi.com/Landing/afterburner/graphics-cards) running. FPS and frametimes need RivaTuner, which comes with it.

## Install

There's no download yet, so you'll need [Rust](https://rustup.rs). Close OpenDeck, then run this in PowerShell from the repo folder:

```powershell
cargo build --release
$plugin = "$env:APPDATA\opendeck\plugins\io.github.mosesyu1028.pc-controls.sdPlugin"
mkdir -Force $plugin
Copy-Item -Recurse -Force manifest.json, assets, target\release\opendeck-pc-controls.exe $plugin
```

## License

[MIT](LICENSE). Icons are from [Material Design Icons](https://pictogrammers.com/library/mdi/) (Apache 2.0).
