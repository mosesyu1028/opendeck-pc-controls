use openaction::{
    Action, Instance, OpenActionResult as Result, async_trait,
    global_events::{DidReceiveGlobalSettingsEvent, GlobalEventHandler, set_global_event_handler},
    visible_instances,
};
use opendeck_pc_controls::{
    audio::{self, AppVolume, Device},
    devices::{self, AudioDevice},
    draw, icons,
    mute::{Knob, MuteSettings},
    process, sensors,
    stats::{self, History, Sources},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};
use tokio::{sync::Notify, task::spawn_blocking, time::timeout};

const REFRESH: Duration = Duration::from_millis(500);
const GRAPH_SECONDS: [u32; 6] = [2, 5, 10, 20, 30, 60];

static CHANGED: Notify = Notify::const_new();
static SELECTED: Mutex<Option<String>> = Mutex::new(None);
/// What each key and knob shows now, so that only changes are sent.
static SHOWN: LazyLock<Mutex<HashMap<String, Value>>> = LazyLock::new(Default::default);
static SETTINGS: LazyLock<Mutex<HashMap<String, Value>>> = LazyLock::new(Default::default);
static KNOBS: LazyLock<Mutex<HashMap<String, Knob>>> = LazyLock::new(Default::default);
static SPEAKERS_MUTE: Mutex<Option<MuteSettings>> = Mutex::new(None);
static MICROPHONE_MUTE: Mutex<Option<MuteSettings>> = Mutex::new(None);
static FRAME_SECONDS: Mutex<u32> = Mutex::new(10);

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct AppSettings {
    app: String,
    name: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct ReadingSettings {
    reading: String,
}

/// Shared by all pages.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct GlobalSettings {
    frame_seconds: Option<u32>,
    speakers_mute: Option<MuteSettings>,
    microphone_mute: Option<MuteSettings>,
}

async fn save_global_settings() -> Result<()> {
    let settings = GlobalSettings {
        frame_seconds: Some(*FRAME_SECONDS.lock().unwrap()),
        speakers_mute: *SPEAKERS_MUTE.lock().unwrap(),
        microphone_mute: *MICROPHONE_MUTE.lock().unwrap(),
    };
    openaction::set_global_settings(settings).await
}

/// Draw again even if nothing changed.
fn redraw(instance: &Instance, settings: &impl Serialize) {
    let settings = serde_json::to_value(settings).unwrap_or_default();
    SETTINGS
        .lock()
        .unwrap()
        .insert(instance.instance_id.clone(), settings);
    SHOWN.lock().unwrap().remove(&instance.instance_id);
    CHANGED.notify_one();
}

/// Whether pressing or releasing this knob switches its mute.
fn switches_mute(instance: &Instance, is_down: bool, settings: MuteSettings) -> bool {
    let mut knobs = KNOBS.lock().unwrap();
    let knob = knobs.entry(instance.instance_id.clone()).or_default();
    if is_down {
        knob.down(Instant::now(), settings)
    } else {
        knob.up(Instant::now(), settings)
    }
}

struct AppKey;

#[async_trait]
impl Action for AppKey {
    const UUID: &'static str = "io.github.mosesyu1028.pc-controls.app";
    type Settings = AppSettings;

    async fn will_appear(&self, instance: &Instance, settings: &AppSettings) -> Result<()> {
        // Opening the page starts without a picked app.
        *SELECTED.lock().unwrap() = None;
        redraw(instance, settings);
        Ok(())
    }

    async fn did_receive_settings(
        &self,
        instance: &Instance,
        settings: &AppSettings,
    ) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn key_down(&self, _: &Instance, settings: &AppSettings) -> Result<()> {
        if settings.app.is_empty() {
            return Ok(());
        }
        *SELECTED.lock().unwrap() = Some(process::app_id(&settings.app));
        CHANGED.notify_one();
        Ok(())
    }

    /// The settings page asks which apps can be chosen.
    async fn send_to_plugin(&self, instance: &Instance, _: &AppSettings, _: &Value) -> Result<()> {
        let apps: Vec<_> = volumes().await.into_iter().map(|app| app.app).collect();
        instance
            .send_to_property_inspector(json!({ "apps": apps }))
            .await
    }
}

struct AppKnob;

#[async_trait]
impl Action for AppKnob {
    const UUID: &'static str = "io.github.mosesyu1028.pc-controls.selected-app";
    type Settings = Value;

    async fn will_appear(&self, instance: &Instance, settings: &Value) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn dial_rotate(&self, _: &Instance, _: &Value, ticks: i16, _: bool) -> Result<()> {
        change_selected(move |app| audio::change_volume(app, i32::from(ticks))).await;
        Ok(())
    }

    async fn dial_down(&self, instance: &Instance, _: &Value) -> Result<()> {
        if switches_mute(instance, true, MuteSettings::default()) {
            tokio::spawn(change_selected(audio::toggle_mute));
        }
        Ok(())
    }

    async fn dial_up(&self, instance: &Instance, _: &Value) -> Result<()> {
        if switches_mute(instance, false, MuteSettings::default()) {
            tokio::spawn(change_selected(audio::toggle_mute));
        }
        Ok(())
    }
}

async fn change_selected(change: impl Fn(&str) -> windows::core::Result<()> + Send + 'static) {
    let Some(app) = SELECTED.lock().unwrap().clone() else {
        return;
    };
    change_audio(move || change(&app)).await;
}

async fn change_audio(change: impl Fn() -> windows::core::Result<()> + Send + 'static) {
    match spawn_blocking(change).await {
        Ok(Ok(())) => CHANGED.notify_one(),
        Ok(Err(err)) => log::error!("Could not change the volume: {err}"),
        Err(err) => log::error!("Volume task failed: {err}"),
    }
}

struct DeviceKnob<const MICROPHONE: bool>;

impl<const MICROPHONE: bool> DeviceKnob<MICROPHONE> {
    const DEVICE: Device = if MICROPHONE {
        Device::Microphone
    } else {
        Device::Speakers
    };
    const MUTE: &'static Mutex<Option<MuteSettings>> = if MICROPHONE {
        &MICROPHONE_MUTE
    } else {
        &SPEAKERS_MUTE
    };

    fn mute_settings() -> MuteSettings {
        Self::MUTE.lock().unwrap().unwrap_or_default()
    }

    fn press(instance: &Instance, is_down: bool) {
        if switches_mute(instance, is_down, Self::mute_settings()) {
            // The release can follow at once, so don't keep it waiting.
            tokio::spawn(change_audio(|| audio::toggle_device_mute(Self::DEVICE)));
        }
    }
}

#[async_trait]
impl<const MICROPHONE: bool> Action for DeviceKnob<MICROPHONE> {
    const UUID: &'static str = if MICROPHONE {
        "io.github.mosesyu1028.pc-controls.microphone"
    } else {
        "io.github.mosesyu1028.pc-controls.speakers"
    };
    type Settings = Value;

    async fn will_appear(&self, instance: &Instance, settings: &Value) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn dial_rotate(&self, _: &Instance, _: &Value, ticks: i16, _: bool) -> Result<()> {
        change_audio(move || audio::change_device_volume(Self::DEVICE, i32::from(ticks))).await;
        Ok(())
    }

    async fn dial_down(&self, instance: &Instance, _: &Value) -> Result<()> {
        Self::press(instance, true);
        Ok(())
    }

    async fn dial_up(&self, instance: &Instance, _: &Value) -> Result<()> {
        Self::press(instance, false);
        Ok(())
    }

    /// The settings page sends an empty message to read the settings, or new ones to save.
    /// They are shared by all pages.
    async fn send_to_plugin(&self, instance: &Instance, _: &Value, payload: &Value) -> Result<()> {
        if payload.get("mode").is_none() {
            return instance
                .send_to_property_inspector(Self::mute_settings())
                .await;
        }
        match serde_json::from_value::<MuteSettings>(payload.clone()) {
            Ok(settings) if settings.is_valid() => {
                *Self::MUTE.lock().unwrap() = Some(settings);
                save_global_settings().await
            }
            _ => {
                log::warn!("Ignored mute settings that are not valid: {payload}");
                Ok(())
            }
        }
    }
}

/// The page to go back to after picking a device.
static RETURN_TO: Mutex<Option<String>> = Mutex::new(None);

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct SelectorSettings {
    kind: Device,
    page: String,
}

impl Default for SelectorSettings {
    fn default() -> Self {
        Self {
            kind: Device::Speakers,
            page: String::new(),
        }
    }
}

/// Shows the device in use, and opens the page with the others.
struct DeviceSelector;

#[async_trait]
impl Action for DeviceSelector {
    const UUID: &'static str = "io.github.mosesyu1028.pc-controls.device-selector";
    type Settings = SelectorSettings;

    async fn will_appear(&self, instance: &Instance, settings: &SelectorSettings) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn did_receive_settings(
        &self,
        instance: &Instance,
        settings: &SelectorSettings,
    ) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn key_down(&self, instance: &Instance, settings: &SelectorSettings) -> Result<()> {
        if settings.page.is_empty() {
            return instance.show_alert().await;
        }
        *RETURN_TO.lock().unwrap() = page_of(instance);
        open_page(instance, &settings.page);
        Ok(())
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct DeviceSettings {
    device: String,
    /// Shown while the device is not connected.
    name: String,
    icon: String,
}

/// Switches to one device, and goes back to the page of the selector.
struct DeviceKey;

#[async_trait]
impl Action for DeviceKey {
    const UUID: &'static str = "io.github.mosesyu1028.pc-controls.device";
    type Settings = DeviceSettings;

    async fn will_appear(&self, instance: &Instance, settings: &DeviceSettings) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn did_receive_settings(
        &self,
        instance: &Instance,
        settings: &DeviceSettings,
    ) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn key_down(&self, instance: &Instance, settings: &DeviceSettings) -> Result<()> {
        let devices = audio_devices().await;
        let Some(device) = find_device(&devices, settings) else {
            return instance.show_alert().await;
        };
        let id = device.id.clone();
        change_audio(move || devices::use_device(&id)).await;
        let page = RETURN_TO.lock().unwrap().take();
        if let Some(page) = page {
            open_page(instance, &page);
        }
        Ok(())
    }

    /// The settings page asks which devices can be chosen.
    async fn send_to_plugin(
        &self,
        instance: &Instance,
        _: &DeviceSettings,
        _: &Value,
    ) -> Result<()> {
        let devices: Vec<_> = audio_devices()
            .await
            .into_iter()
            .map(|device| json!({ "id": device.id, "name": device.name, "kind": device.kind }))
            .collect();
        instance
            .send_to_property_inspector(json!({ "devices": devices }))
            .await
    }
}

/// Windows can give a device a new ID, for example on another USB port.
fn find_device<'a>(
    devices: &'a [AudioDevice],
    settings: &DeviceSettings,
) -> Option<&'a AudioDevice> {
    let same_id = devices.iter().find(|device| device.id == settings.device);
    same_id.or_else(|| {
        let kind = kind_of(&settings.device);
        devices
            .iter()
            .find(|device| device.name == settings.name && device.kind == kind)
    })
}

/// The IDs of microphones start differently.
fn kind_of(id: &str) -> Device {
    if id.starts_with("{0.0.1.") {
        Device::Microphone
    } else {
        Device::Speakers
    }
}

/// Instance IDs are made of the device, the page, the controller, the position and an index.
fn page_of(instance: &Instance) -> Option<String> {
    let rest = instance
        .instance_id
        .strip_prefix(&instance.device_id)?
        .strip_prefix('.')?;
    rest.rsplitn(4, '.').nth(3).map(str::to_string)
}

/// Plugins can't switch pages themselves, but OpenDeck has a command for it.
fn open_page(instance: &Instance, page: &str) {
    let message =
        json!({ "event": "switchProfile", "device": instance.device_id, "profile": page });
    let Some(opendeck) = process::parent() else {
        log::error!("Could not find OpenDeck to open the page {page}");
        return;
    };
    let command = tokio::process::Command::new(opendeck)
        .args(["--process-message", &message.to_string()])
        .spawn();
    if let Err(err) = command {
        log::error!("Could not open the page {page}: {err}");
    }
}

async fn audio_devices() -> Vec<AudioDevice> {
    match spawn_blocking(devices::devices).await {
        Ok(Ok(devices)) => devices,
        Ok(Err(err)) => {
            log::error!("Could not list the audio devices: {err}");
            Vec::new()
        }
        Err(err) => {
            log::error!("Audio device task failed: {err}");
            Vec::new()
        }
    }
}

async fn show_device_keys() -> Result<()> {
    let selectors = on_deck(DeviceSelector::UUID).await;
    let keys = on_deck(DeviceKey::UUID).await;
    if selectors.is_empty() && keys.is_empty() {
        return Ok(());
    }
    let devices = audio_devices().await;
    for selector in selectors {
        let kind = settings_of::<SelectorSettings>(&selector).kind;
        let current = devices
            .iter()
            .find(|device| device.kind == kind && device.in_use);
        let name = current.map_or("None", |device| device.name.as_str());
        show_on_key(
            &selector,
            draw::device_key(name, "", kind, false, current.is_some()),
        )
        .await?;
    }
    for key in keys {
        let settings: DeviceSettings = settings_of(&key);
        let device = find_device(&devices, &settings);
        let name = match device {
            Some(device) => &device.name,
            None if settings.name.is_empty() => "Pick device",
            None => &settings.name,
        };
        let in_use = device.is_some_and(|device| device.in_use);
        let svg = draw::device_key(
            name,
            &settings.icon,
            kind_of(&settings.device),
            in_use,
            device.is_some(),
        );
        show_on_key(&key, svg).await?;
    }
    Ok(())
}

struct Reading;

#[async_trait]
impl Action for Reading {
    const UUID: &'static str = "io.github.mosesyu1028.pc-controls.reading";
    type Settings = ReadingSettings;

    async fn will_appear(&self, instance: &Instance, settings: &ReadingSettings) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn did_receive_settings(
        &self,
        instance: &Instance,
        settings: &ReadingSettings,
    ) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        instance: &Instance,
        _: &ReadingSettings,
        _: &Value,
    ) -> Result<()> {
        send_stats(instance).await
    }
}

struct Graph;

/// The settings pages ask which stats can be chosen, and their colors.
async fn send_stats(instance: &Instance) -> Result<()> {
    let mut sources = Sources::default();
    (sources.readings, sources.sensors) = sensors::readings().unwrap_or_default();
    let choices = sources.choices().into_iter().enumerate();
    let choices: Vec<_> = choices
        .filter_map(|(i, (id, name))| {
            let color = sources.stat(&id)?.color;
            Some(json!({ "id": id, "name": name, "color": color, "common": i < stats::COMMON.len() }))
        })
        .collect();
    instance
        .send_to_property_inspector(json!({ "stats": choices }))
        .await
}

/// Empty text and zero mean the default.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct GraphSettings {
    stat: String,
    second_stat: String,
    color: String,
    second_color: String,
    seconds: usize,
    most: f32,
}

impl GraphSettings {
    fn seconds(&self) -> usize {
        match self.seconds {
            0 => 60,
            seconds => seconds.clamp(10, stats::MOST_SECONDS),
        }
    }
}

#[async_trait]
impl Action for Graph {
    const UUID: &'static str = "io.github.mosesyu1028.pc-controls.graph";
    type Settings = GraphSettings;

    async fn will_appear(&self, instance: &Instance, settings: &GraphSettings) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn did_receive_settings(
        &self,
        instance: &Instance,
        settings: &GraphSettings,
    ) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        instance: &Instance,
        _: &GraphSettings,
        _: &Value,
    ) -> Result<()> {
        send_stats(instance).await
    }
}

struct FrameGraph;

#[async_trait]
impl Action for FrameGraph {
    const UUID: &'static str = "io.github.mosesyu1028.pc-controls.frametime-graph";
    type Settings = Value;

    async fn will_appear(&self, instance: &Instance, settings: &Value) -> Result<()> {
        redraw(instance, settings);
        Ok(())
    }

    async fn dial_rotate(&self, _: &Instance, _: &Value, ticks: i16, _: bool) -> Result<()> {
        {
            let mut seconds = FRAME_SECONDS.lock().unwrap();
            let last = GRAPH_SECONDS.len() as i16 - 1;
            let index = GRAPH_SECONDS
                .iter()
                .position(|s| *s == *seconds)
                .unwrap_or(2) as i16;
            *seconds = GRAPH_SECONDS[index.saturating_add(ticks).clamp(0, last) as usize];
        }
        CHANGED.notify_one();
        save_global_settings().await
    }
}

async fn volumes() -> Vec<AppVolume> {
    match spawn_blocking(audio::apps).await {
        Ok(Ok(apps)) => apps,
        Ok(Err(err)) => {
            log::error!("Could not read the app volumes: {err}");
            Vec::new()
        }
        Err(err) => {
            log::error!("Volume task failed: {err}");
            Vec::new()
        }
    }
}

fn is_new(instance: &Instance, content: &Value) -> bool {
    let mut shown = SHOWN.lock().unwrap();
    if shown.get(&instance.instance_id) == Some(content) {
        return false;
    }
    shown.insert(instance.instance_id.clone(), content.clone());
    true
}

async fn show_on_key(instance: &Instance, svg: String) -> Result<()> {
    if !is_new(instance, &json!(svg)) {
        return Ok(());
    }
    use base64::{Engine, engine::general_purpose::STANDARD};
    let image = format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg));
    instance.set_image(Some(image), None).await
}

async fn show_on_knob(instance: &Instance, feedback: Value) -> Result<()> {
    if is_new(instance, &feedback) {
        instance.set_feedback(&feedback).await?;
    }
    Ok(())
}

fn settings_of<S: Default + serde::de::DeserializeOwned>(instance: &Instance) -> S {
    let settings = SETTINGS.lock().unwrap().get(&instance.instance_id).cloned();
    settings
        .and_then(|settings| serde_json::from_value(settings).ok())
        .unwrap_or_default()
}

/// Keys and knobs in the order they have on the deck.
async fn on_deck(uuid: &'static str) -> Vec<Arc<Instance>> {
    let mut instances = visible_instances(uuid).await;
    instances.sort_by_key(|instance| {
        let place = instance.coordinates.as_ref();
        place.map_or((0, 0), |place| (place.row, place.column))
    });
    instances
}

async fn show_devices() -> Result<()> {
    for (uuid, device, title) in [
        (DeviceKnob::<false>::UUID, Device::Speakers, "Volume"),
        (DeviceKnob::<true>::UUID, Device::Microphone, "Microphone"),
    ] {
        let knobs = on_deck(uuid).await;
        if knobs.is_empty() {
            continue;
        }
        // There is no volume while no microphone or speaker is connected.
        let volume = spawn_blocking(move || audio::device_volume(device)).await;
        let volume = volume.ok().and_then(|volume| volume.ok());
        let muted = volume.is_some_and(|(_, muted)| muted);
        let level = volume.filter(|_| !muted).map(|(level, _)| level);
        let value = match level {
            _ if muted => "Muted".into(),
            Some(level) => format!("{level}%"),
            None => "–".into(),
        };
        let feedback = json!({
            "title": title,
            "icon": draw::audio_icon(device, muted),
            "value": value,
            "indicator": level.unwrap_or(0),
        });
        for knob in knobs {
            show_on_knob(&knob, feedback.clone()).await?;
        }
    }
    Ok(())
}

async fn show_apps() -> Result<()> {
    let keys = on_deck(AppKey::UUID).await;
    let knobs = on_deck(AppKnob::UUID).await;
    if keys.is_empty() && knobs.is_empty() {
        return Ok(());
    }

    let volumes = volumes().await;
    let mut names = HashMap::new();
    let mut apps = Vec::new();
    for key in keys {
        let settings: AppSettings = settings_of(&key);
        let app = process::app_id(&settings.app);
        let name = if settings.name.is_empty() {
            app.clone()
        } else {
            settings.name
        };
        if !app.is_empty() {
            names.insert(app.clone(), name.clone());
        }
        apps.push((key, app, name));
    }

    let selected = SELECTED.lock().unwrap().clone().unwrap_or_default();

    for (key, app, name) in apps {
        let volume = volumes.iter().find(|volume| volume.app == app);
        let name = if app.is_empty() {
            "Pick app".into()
        } else {
            name
        };
        let icon = icon(&app, volume).await;
        let is_selected = !app.is_empty() && app == selected;
        show_on_key(
            &key,
            draw::app_key(&name, icon.as_deref(), volume, is_selected),
        )
        .await?;
    }

    let volume = volumes.iter().find(|volume| volume.app == selected);
    for knob in knobs {
        let value = match volume {
            Some(volume) if volume.muted => "Muted".into(),
            Some(volume) => format!("{}%", volume.volume),
            None => "–".into(),
        };
        let level = volume
            .filter(|volume| !volume.muted)
            .map_or(0, |volume| volume.volume);
        let name = names.get(&selected).unwrap_or(&selected);
        show_on_knob(
            &knob,
            json!({
                "title": if name.is_empty() { "Pick app" } else { name },
                "icon": icon(&selected, volume).await.unwrap_or_else(draw::no_app_icon),
                "value": value,
                "indicator": level,
            }),
        )
        .await?;
    }
    Ok(())
}

async fn icon(app: &str, volume: Option<&AppVolume>) -> Option<String> {
    if app.is_empty() {
        return None;
    }
    let app = app.to_string();
    let path = volume.map(|volume| volume.path.clone());
    spawn_blocking(move || icons::app_icon(&app, path.as_deref()))
        .await
        .ok()?
}

async fn show_readings(sources: &Sources) -> Result<()> {
    for key in on_deck(Reading::UUID).await {
        let settings: ReadingSettings = settings_of(&key);
        if let Some(stat) = sources.stat(&settings.reading) {
            show_on_key(&key, draw::reading_key(&stat)).await?;
        }
    }
    Ok(())
}

async fn show_graphs(
    afterburner_running: bool,
    sources: &Sources,
    history: &History,
) -> Result<()> {
    for instance in on_deck(Graph::UUID).await {
        let on_key = instance.controller == "Keypad";
        let settings: GraphSettings = settings_of(&instance);
        let seconds = settings.seconds();
        let lines: Vec<_> = [
            (&settings.stat, &settings.color),
            (&settings.second_stat, &settings.second_color),
        ]
        .into_iter()
        .filter_map(|(id, color)| {
            let stat = sources.stat(id)?;
            Some(draw::Line {
                color: if is_color(color) {
                    color.clone()
                } else {
                    stat.color.into()
                },
                values: history.last(id, seconds),
                stat,
            })
        })
        .collect();
        let most = (settings.most > 0.0).then_some(settings.most);
        let svg = if afterburner_running || lines.is_empty() {
            draw::graph(&lines, seconds, most, on_key)
        } else {
            draw::message(
                if on_key {
                    "No data"
                } else {
                    "Afterburner is off"
                },
                on_key,
            )
        };
        if on_key {
            show_on_key(&instance, svg).await?;
        } else {
            show_on_knob(&instance, json!({ "graph": svg })).await?;
        }
    }
    Ok(())
}

/// The color comes from the settings and ends up in a picture.
fn is_color(color: &str) -> bool {
    let digits = color.strip_prefix('#').unwrap_or_default();
    digits.len() == 6 && digits.chars().all(|digit| digit.is_ascii_hexdigit())
}

async fn show_frame_graphs(frames: &sensors::Frames) -> Result<()> {
    let seconds = *FRAME_SECONDS.lock().unwrap();
    let knobs = on_deck(FrameGraph::UUID).await;
    for (part, knob) in knobs.iter().enumerate() {
        let svg = if !frames.times.is_empty() {
            draw::frame_graph(&frames.times, seconds, part, knobs.len())
        } else if part > 0 {
            draw::message("", false)
        } else if frames.rivatuner_running {
            draw::message("No game running", false)
        } else {
            draw::message("RivaTuner is off", false)
        };
        show_on_knob(knob, json!({ "graph": svg })).await?;
    }
    Ok(())
}

async fn update_loop() {
    let mut sources = Sources::default();
    let mut history = History::default();
    let mut afterburner_running = false;
    let mut next_reading = Instant::now();
    loop {
        sources.frames.update();
        // Afterburner measures once per second by default.
        if next_reading <= Instant::now() {
            next_reading += Duration::from_secs(1);
            let readings = sensors::readings();
            afterburner_running = readings.is_some();
            (sources.readings, sources.sensors) = readings.unwrap_or_default();
            history.add(&sources);
        }

        let result = async {
            show_devices().await?;
            show_device_keys().await?;
            show_apps().await?;
            show_readings(&sources).await?;
            show_graphs(afterburner_running, &sources, &history).await?;
            show_frame_graphs(&sources.frames).await
        };
        if let Err(err) = result.await {
            log::error!("Could not update the deck: {err}");
        }
        let _ = timeout(REFRESH, CHANGED.notified()).await;
    }
}

struct Handler;

#[async_trait]
impl GlobalEventHandler for Handler {
    async fn plugin_ready(&self) -> Result<()> {
        log::info!(
            "Plugin ready, Afterburner running: {}",
            sensors::readings().is_some()
        );
        openaction::get_global_settings().await?;
        tokio::spawn(update_loop());
        Ok(())
    }

    async fn did_receive_global_settings(
        &self,
        event: DidReceiveGlobalSettingsEvent,
    ) -> Result<()> {
        let settings: GlobalSettings =
            serde_json::from_value(event.payload.settings).unwrap_or_default();
        if let Some(seconds) = settings.frame_seconds.filter(|s| GRAPH_SECONDS.contains(s)) {
            *FRAME_SECONDS.lock().unwrap() = seconds;
        }
        *SPEAKERS_MUTE.lock().unwrap() = settings.speakers_mute.filter(MuteSettings::is_valid);
        *MICROPHONE_MUTE.lock().unwrap() = settings.microphone_mute.filter(MuteSettings::is_valid);
        CHANGED.notify_one();
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    set_global_event_handler(&Handler);
    openaction::register_action(DeviceKnob::<false>).await;
    openaction::register_action(DeviceKnob::<true>).await;
    openaction::register_action(DeviceSelector).await;
    openaction::register_action(DeviceKey).await;
    openaction::register_action(AppKey).await;
    openaction::register_action(AppKnob).await;
    openaction::register_action(Reading).await;
    openaction::register_action(Graph).await;
    openaction::register_action(FrameGraph).await;
    openaction::run(std::env::args().collect()).await
}
