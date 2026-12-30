//! Prints the live values and saves every picture as PNG in the given folder.

use opendeck_pc_controls::{
    audio, draw, icons, process, sensors,
    stats::{COMMON, Sources},
};
use resvg::{tiny_skia, usvg};
use std::{fs, path::Path, thread::sleep, time::Duration};

fn save(folder: &Path, name: &str, svg: &str) {
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(svg, &options).expect(name);
    let size = tree.size().to_int_size();
    let mut image = tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
    resvg::render(&tree, Default::default(), &mut image.as_mut());
    image.save_png(folder.join(format!("{name}.png"))).unwrap();
}

fn main() {
    let folder = std::env::args().nth(1).expect("folder");
    let folder = Path::new(&folder);
    fs::create_dir_all(folder).unwrap();

    let mut sources = Sources::default();
    let frames = &mut sources.frames;
    for _ in 0..12 {
        frames.update();
        sleep(Duration::from_millis(500));
    }
    let total: u64 = frames.times.iter().map(|time| u64::from(*time)).sum();
    println!("{} frames in {} ms", frames.times.len(), total / 1000);

    // Extra icons for profile buttons: name and SVG file.
    for file in std::env::args().skip(2) {
        let name = Path::new(&file)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        save(folder, &name, &fs::read_to_string(&file).unwrap());
    }

    (sources.readings, sources.sensors) = sensors::readings().expect("Afterburner");
    let frames = &mut sources.frames;
    println!("fps {:?}, 1% low {:?}", frames.fps(), frames.low_fps());
    for (name, _) in COMMON {
        save(
            folder,
            name,
            &draw::reading_key(&sources.stat(name).unwrap()),
        );
    }

    let apps = audio::apps().unwrap();
    println!("{apps:?}");
    for (i, app) in ["firefox", "discord", "steam"].into_iter().enumerate() {
        let volume = apps.iter().find(|volume| volume.app == app);
        let path = volume
            .map(|v| v.path.clone())
            .or_else(|| process::find(app));
        let icon = icons::app_icon(app, path.as_deref());
        println!("{app}: icon {}", icon.is_some());
        save(
            folder,
            app,
            &draw::app_key(app, icon.as_deref(), volume, i == 0),
        );
        if let Some(volume) = volume {
            let muted = audio::AppVolume {
                muted: true,
                ..volume.clone()
            };
            save(
                folder,
                &format!("{app}-muted"),
                &draw::app_key(app, icon.as_deref(), Some(&muted), true),
            );
        }
    }

    let line = |id: &str, height: f32| {
        let stat = sources.stat(id).unwrap();
        draw::Line {
            color: stat.color.into(),
            values: (0..60)
                .map(|i| Some(height * (1.0 + 0.5 * (i as f32 / 5.0).sin())))
                .collect(),
            stat,
        }
    };
    let long = "sensor:CPU13 temperature";
    for (name, lines) in [
        ("one", vec![line("gpu_usage", 50.0)]),
        (
            "two",
            vec![line("cpu_usage", 25.0), line("gpu_usage", 60.0)],
        ),
        ("mixed", vec![line("ram", 14.0), line("power", 160.0)]),
        ("long", vec![line(long, 50.0)]),
        (
            "longs",
            vec![line(long, 50.0), line("sensor:GPU1 memory clock", 9000.0)],
        ),
        ("none", vec![]),
    ] {
        save(
            folder,
            &format!("key-{name}"),
            &draw::graph(&lines, 60, None, true),
        );
        save(
            folder,
            &format!("knob-{name}"),
            &draw::graph(&lines, 60, None, false),
        );
    }

    let frames = &mut sources.frames;
    if frames.times.is_empty() {
        frames.times = (0..1500)
            .map(|i| {
                if i % 370 == 0 {
                    31000
                } else {
                    6900 + i * 37 % 900
                }
            })
            .collect();
    }
    for part in 0..2 {
        save(
            folder,
            &format!("frames{part}"),
            &draw::frame_graph(&frames.times, 10, part, 2),
        );
    }
}
