//! Lists the audio devices, or switches to one: devices [id]

use opendeck_pc_controls::devices;

fn main() -> windows::core::Result<()> {
    if let Some(id) = std::env::args().nth(1) {
        devices::use_device(&id)?;
    }
    for device in devices::devices()? {
        println!("{device:?}");
    }
    Ok(())
}
