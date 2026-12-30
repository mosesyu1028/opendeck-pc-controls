//! Changes the volume of one app, to test it: volume <app> <ticks | mute>

use opendeck_pc_controls::audio;

fn main() -> windows::core::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    match args[2].parse() {
        Ok(ticks) => audio::change_volume(&args[1], ticks)?,
        Err(_) => audio::toggle_mute(&args[1])?,
    }
    println!("{:?}", audio::apps()?);
    Ok(())
}
