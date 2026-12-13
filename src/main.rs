#![windows_subsystem = "windows"]

mod platform;
mod views;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    io::{self, BufRead, Write},
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

const GOALS: [u64; 4] = [33, 99, 100, 0];
const MAX_COUNT: u64 = 9_007_199_254_740_991;
const DEFAULT_SHORTCUT: &str = "Ctrl+Alt+J";
const MODIFIERS: [(&str, u32); 3] = [("Ctrl", 2), ("Alt", 1), ("Shift", 4)];
const SOURCE: &str = "https://hadeethenc.com";

#[derive(Deserialize)]
struct Goal {
    goal: u64,
    label: String,
    width: u32,
    tint: String,
    shade: String,
    active: String,
}

#[derive(Deserialize)]
struct Content {
    phrases: [[String; 3]; 5],
    goals: Vec<Goal>,
    readings: [[String; 5]; 4],
    languages: Vec<(String, String)>,
    menu: Value,
}

#[derive(Deserialize, Serialize)]
struct Translation {
    text: String,
    #[serde(default, deserialize_with = "nullable_string")]
    citation: String,
}

fn nullable_string<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Option::<String>::deserialize(deserializer).map(Option::unwrap_or_default)
}

#[derive(Deserialize, Serialize)]
struct Cache {
    day: i64,
    id: String,
    #[serde(default)]
    texts: BTreeMap<String, Translation>,
    #[serde(default, skip_serializing)]
    text: Option<String>,
    #[serde(default, skip_serializing)]
    citation: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct State {
    phrase: usize,
    goal: u64,
    guided: bool,
    counts: [u64; 5],
    steps: u64,
    language: String,
    taskbar: bool,
    quick_count: bool,
    shortcut: String,
    shortcut_enabled: bool,
    cache: Option<Cache>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            phrase: 0,
            goal: 33,
            guided: false,
            counts: [0; 5],
            steps: 0,
            language: "en".into(),
            taskbar: true,
            quick_count: true,
            shortcut: DEFAULT_SHORTCUT.into(),
            shortcut_enabled: true,
            cache: None,
        }
    }
}

impl State {
    fn normalize(&mut self, content: &Content) {
        if self.phrase >= self.counts.len() {
            self.phrase = 0;
        }
        if !GOALS.contains(&self.goal) {
            self.goal = 33;
        }
        self.steps = self.steps.min(100);
        for count in &mut self.counts {
            *count = (*count).min(MAX_COUNT);
        }
        if !content
            .languages
            .iter()
            .any(|(code, _)| code == &self.language)
        {
            self.language = "en".into();
        }
        self.shortcut = parse_shortcut(&self.shortcut)
            .map_or_else(|| DEFAULT_SHORTCUT.into(), |binding| binding.label);
        if let Some(cache) = &mut self.cache
            && let Some(text) = cache.text.take()
        {
            cache.texts.entry("en".into()).or_insert(Translation {
                text,
                citation: cache.citation.take().unwrap_or_default(),
            });
        }
    }
}

struct Binding {
    label: String,
    modifiers: u32,
    key: u32,
}

fn parse_shortcut(value: &str) -> Option<Binding> {
    let mut parts: Vec<_> = value.split('+').map(str::trim).collect();
    let key = parts.pop()?.to_ascii_uppercase();
    let mut modifiers = 0;
    for part in parts {
        let (_, bit) = MODIFIERS
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(part))?;
        if modifiers & bit != 0 {
            return None;
        }
        modifiers |= bit;
    }
    if modifiers & 3 == 0 {
        return None;
    }
    let virtual_key = match key.as_bytes() {
        [byte] if byte.is_ascii_uppercase() || byte.is_ascii_digit() => u32::from(*byte),
        _ => {
            let number = key.strip_prefix('F')?.parse::<u32>().ok()?;
            if !(1..=12).contains(&number) || key != format!("F{number}") {
                return None;
            }
            111 + number
        }
    };
    let mut label: Vec<_> = MODIFIERS
        .iter()
        .filter(|(_, bit)| modifiers & bit != 0)
        .map(|(name, _)| *name)
        .collect();
    label.push(&key);
    Some(Binding {
        label: label.join("+"),
        modifiers,
        key: virtual_key,
    })
}

#[derive(Deserialize)]
#[serde(default)]
struct Input {
    #[serde(rename = "type")]
    ty: String,
    target: String,
    width: f64,
    height: f64,
    id: String,
    kind: String,
    value: Value,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            ty: String::new(),
            target: String::new(),
            width: 0.,
            height: 0.,
            id: String::new(),
            kind: String::new(),
            value: Value::Null,
        }
    }
}

enum Event {
    Input(Input),
    Translation {
        day: i64,
        id: String,
        language: String,
        result: Option<Translation>,
    },
    Eof,
}

struct App {
    content: Content,
    state: State,
    file: Option<PathBuf>,
    page: &'static str,
    reset: bool,
    phrase_picker: bool,
    language_picker: bool,
    width: f64,
    height: f64,
    day: i64,
    calendar: String,
    hotkey: Option<(platform::Hotkey, String)>,
    shortcut_status: String,
    draft_key: String,
    draft_modifiers: u32,
    pending: HashSet<(i64, String)>,
    events: Sender<Event>,
}

impl App {
    fn new(events: Sender<Event>) -> Self {
        let content: Content =
            serde_json::from_str(include_str!("content.json")).expect("embedded content");
        let file = env::var_os("FENN_DATA_DIR")
            .map(|directory| PathBuf::from(directory).join("state.json"));
        let mut state: State = file
            .as_ref()
            .and_then(|path| match fs::read(path) {
                Ok(data) => serde_json::from_slice(&data)
                    .inspect_err(|error| eprintln!("Could not read dhikr data: {error}"))
                    .ok(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => {
                    eprintln!("Could not read dhikr data: {error}");
                    None
                }
            })
            .unwrap_or_default();
        state.normalize(&content);
        let binding = parse_shortcut(&state.shortcut).expect("normalized shortcut");
        let draft_key = binding.label.rsplit('+').next().unwrap_or_default().into();
        Self {
            content,
            state,
            file,
            page: "counter",
            reset: false,
            phrase_picker: false,
            language_picker: false,
            width: 104.,
            height: 36.,
            day: i64::MIN,
            calendar: String::new(),
            hotkey: None,
            shortcut_status: String::new(),
            draft_key,
            draft_modifiers: binding.modifiers,
            pending: HashSet::new(),
            events,
        }
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let temp = file.with_extension("json.tmp");
        let result = (|| -> io::Result<()> {
            fs::create_dir_all(file.parent().expect("state directory"))?;
            fs::write(&temp, serde_json::to_vec(&self.state)?)?;
            fs::rename(&temp, file)
        })();
        if let Err(error) = result {
            eprintln!("Could not save dhikr data: {error}");
        }
    }

    fn update_day(&mut self) -> bool {
        let date = platform::local_date();
        let day = date.to_rata_die()
            - icu_calendar::Date::try_new_iso(1970, 1, 1)
                .unwrap()
                .to_rata_die();
        if day == self.day {
            return false;
        }
        self.day = day;
        self.calendar = platform::calendar_caption(&date);
        self.load_reading();
        true
    }

    fn reading(&self) -> &[String; 5] {
        &self.content.readings[self.day.rem_euclid(self.content.readings.len() as i64) as usize]
    }

    fn cached(&self, language: &str) -> Option<&Translation> {
        let cache = self.state.cache.as_ref()?;
        if cache.day != self.day || cache.id != self.reading()[0] {
            return None;
        }
        cache
            .texts
            .get(language)
            .filter(|entry| !entry.text.trim().is_empty())
    }

    fn load_reading(&mut self) {
        let day = self.day;
        let id = self.reading()[0].clone();
        for language in ["ar".to_owned(), self.state.language.clone()] {
            if self.cached(&language).is_some() || !self.pending.insert((day, language.clone())) {
                continue;
            }
            let tx = self.events.clone();
            let id = id.clone();
            thread::spawn(move || {
                let result = translation(&id, &language);
                let _ = tx.send(Event::Translation {
                    day,
                    id,
                    language,
                    result,
                });
            });
        }
    }

    fn translation_finished(
        &mut self,
        day: i64,
        id: String,
        language: String,
        result: Option<Translation>,
    ) -> bool {
        self.pending.remove(&(day, language.clone()));
        if day != self.day || id != self.reading()[0] {
            return false;
        }
        if let Some(entry) = result {
            if self
                .state
                .cache
                .as_ref()
                .is_none_or(|cache| cache.day != day || cache.id != id)
            {
                self.state.cache = Some(Cache {
                    day,
                    id,
                    texts: BTreeMap::new(),
                    text: None,
                    citation: None,
                });
            }
            self.state
                .cache
                .as_mut()
                .expect("cache for today")
                .texts
                .insert(language, entry);
            self.save();
        }
        true
    }

    fn assign_shortcut(&mut self, binding: Binding) {
        if self.state.shortcut_enabled {
            let id = match &self.hotkey {
                Some((_, label)) if label == &binding.label => {
                    self.shortcut_status.clear();
                    return;
                }
                Some((key, _)) => key.next_id(),
                None => 1,
            };
            match platform::Hotkey::register(binding.modifiers, binding.key, id) {
                Ok(key) => self.hotkey = Some((key, binding.label.clone())),
                Err(error) => {
                    self.shortcut_status = if error.raw_os_error() == Some(1409) {
                        format!(
                            "{} is already in use. Try another combination.",
                            binding.label
                        )
                    } else {
                        format!("Windows couldn’t register {}.", binding.label)
                    };
                    return;
                }
            }
        }
        self.state.shortcut = binding.label;
        self.shortcut_status.clear();
        self.save();
    }

    fn current(&self) -> (&[String; 3], u64, u64) {
        if !self.state.guided {
            let index = self.state.phrase;
            return (
                &self.content.phrases[index],
                self.state.counts[index],
                self.state.goal,
            );
        }
        let phase = (self.state.steps / 33).min(2) as usize;
        (
            &self.content.phrases[phase],
            self.state.steps - phase as u64 * 33,
            [33, 33, 34][phase],
        )
    }

    fn add_counts(&mut self, amount: u64) {
        if self.state.guided {
            self.state.steps = (self.state.steps + amount) % 101;
        } else {
            let count = &mut self.state.counts[self.state.phrase];
            *count = count.saturating_add(amount).min(MAX_COUNT);
        }
        self.reset = false;
        self.save();
    }

    /// Apply one action and return whether the surfaces need a redraw.
    fn control(&mut self, input: Input, responses: &mut Vec<Value>) -> bool {
        let id = input.id.as_str();
        let kind = input.kind.as_str();
        let value = input.value;
        match (id, kind) {
            ("shortcut:key", "change") => {
                if let Some(key) = value.as_str() {
                    self.draft_key = key.chars().take(16).collect();
                }
                return false;
            }
            ("shortcut:key", "submit") | ("shortcut:apply", "click") => {
                if kind == "submit"
                    && let Some(key) = value.as_str()
                {
                    self.draft_key = key.chars().take(16).collect();
                }
                let mut keys: Vec<_> = MODIFIERS
                    .iter()
                    .filter(|(_, bit)| self.draft_modifiers & bit != 0)
                    .map(|(key, _)| *key)
                    .collect();
                keys.push(&self.draft_key);
                if let Some(binding) = parse_shortcut(&keys.join("+")) {
                    self.assign_shortcut(binding);
                } else {
                    self.shortcut_status =
                        "Use Ctrl or Alt with a letter, number, or F1–F12. Shift is optional."
                            .into();
                }
            }
            ("setting:shortcutEnabled", "change") => {
                let Some(enabled) = value.as_bool() else {
                    return false;
                };
                self.state.shortcut_enabled = enabled;
                self.save();
                if enabled {
                    self.assign_shortcut(
                        parse_shortcut(&self.state.shortcut).expect("normalized shortcut"),
                    );
                } else {
                    self.hotkey = None;
                    self.shortcut_status.clear();
                }
            }
            ("setting:taskbar", "change")
            | ("setting:quickCount", "change")
            | ("taskbar:hide", "click") => {
                let enabled = if id == "taskbar:hide" {
                    false
                } else {
                    let Some(enabled) = value.as_bool() else {
                        return false;
                    };
                    enabled
                };
                if id == "setting:quickCount" {
                    self.state.quick_count = enabled;
                } else {
                    self.state.taskbar = enabled;
                    if !enabled {
                        responses.push(json!({"type":"close_popup"}));
                    }
                }
                self.save();
            }
            ("tile:strip", "click") => {
                let Some(x) = value["x"].as_f64() else {
                    return false;
                };
                if self.state.quick_count && x >= self.width - 30. {
                    self.add_counts(1);
                } else {
                    responses.push(json!({"type":"open_page"}));
                    return false;
                }
            }
            ("tile:plus", "click") if self.state.quick_count => self.add_counts(1),
            ("plus", "click") => self.add_counts(1),
            ("plus", "key")
                if matches!(value["key"].as_str(), Some("Space" | "Enter"))
                    && value["repeat"].as_bool() != Some(true) =>
            {
                self.add_counts(1)
            }
            ("minus", "click") => {
                let count = if self.state.guided {
                    &mut self.state.steps
                } else {
                    &mut self.state.counts[self.state.phrase]
                };
                *count = count.saturating_sub(1);
                self.reset = false;
                self.save();
            }
            ("reset:ask", "click") => self.reset = true,
            ("reset:cancel", "click") => self.reset = false,
            ("reset:confirm", "click") if self.reset => {
                if self.state.guided {
                    self.state.steps = 0;
                } else {
                    self.state.counts[self.state.phrase] = 0;
                }
                self.reset = false;
                self.save();
            }
            ("goal:pick", "click") if !self.state.guided => {
                let (Some(mut x), Some(y)) = (value["x"].as_f64(), value["y"].as_f64()) else {
                    return false;
                };
                if !(0. ..26.).contains(&y) {
                    return false;
                }
                let Some(goal) = self.content.goals.iter().find(|goal| {
                    if (0. ..f64::from(goal.width)).contains(&x) {
                        return true;
                    }
                    x -= f64::from(goal.width + 5);
                    false
                }) else {
                    return false;
                };
                self.state.goal = goal.goal;
                self.reset = false;
                self.save();
            }
            ("goal", "change") => {
                let Some(goal) = value["index"]
                    .as_u64()
                    .and_then(|index| GOALS.get(index as usize))
                else {
                    return false;
                };
                self.state.goal = *goal;
                self.reset = false;
                self.save();
            }
            ("mode:free" | "mode:guided", "click") | ("mode", "change") => {
                self.state.guided = if kind == "click" {
                    id == "mode:guided"
                } else {
                    match value["index"].as_u64() {
                        Some(0) => false,
                        Some(1) => true,
                        _ => return false,
                    }
                };
                self.reset = false;
                self.save();
            }
            ("phrase:toggle", "click") => self.phrase_picker = !self.phrase_picker,
            ("language:toggle", "click") => self.language_picker = !self.language_picker,
            ("reading:retry", "click") => self.load_reading(),
            ("source" | "source:excerpt", "click") => {
                let language = if id == "source" {
                    &self.state.language
                } else {
                    "en"
                };
                responses.push(json!({"type":"open","target":format!("{SOURCE}/{language}/browse/hadith/{}",self.reading()[0])}));
                return false;
            }
            (
                "nav:settings" | "open:settings" | "nav:reading" | "open:reading" | "nav:counter"
                | "open:counter",
                "click",
            ) => {
                self.page = if id.ends_with("settings") {
                    "settings"
                } else if id.ends_with("reading") {
                    "reading"
                } else {
                    "counter"
                };
                self.reset = false;
                if id.starts_with("open:") {
                    responses.extend([json!({"type":"close_popup"}), json!({"type":"show"})]);
                }
            }
            (id, "click") if id.starts_with("shortcut:modifier:") => {
                let Some((_, bit)) = MODIFIERS
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(&id[18..]))
                else {
                    return false;
                };
                self.draft_modifiers ^= bit;
            }
            (id, "click") if id.starts_with("phrase:") => {
                let Ok(index) = id[7..].parse::<usize>() else {
                    return false;
                };
                if index >= self.state.counts.len() {
                    return false;
                }
                self.state.phrase = index;
                self.phrase_picker = false;
                self.reset = false;
                self.save();
            }
            (id, "click") if id.starts_with("language:") => {
                let code = &id[9..];
                if !self
                    .content
                    .languages
                    .iter()
                    .any(|(language, _)| language == code)
                {
                    return false;
                }
                self.state.language = code.into();
                self.language_picker = false;
                self.save();
                self.load_reading();
            }
            _ => return false,
        }
        true
    }
}

fn translation(id: &str, language: &str) -> Option<Translation> {
    let result = match platform::fetch_translation(id, language) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("Hadith request ({language}) failed: {error}");
            return None;
        }
    };
    let payload: Value = serde_json::from_slice(&result).ok()?;
    let entry_id = &payload["id"];
    if entry_id.as_str() != Some(id) && entry_id.as_u64() != id.parse::<u64>().ok() {
        return None;
    }
    let text = payload["hadeeth"].as_str()?.trim();
    if text.is_empty() {
        return None;
    }
    let citation = ["grade", "attribution"]
        .iter()
        .filter_map(|key| payload[*key].as_str())
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    Some(Translation {
        text: text.into(),
        citation: citation.chars().take(300).collect(),
    })
}

fn read_input(tx: Sender<Event>) {
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else {
            break;
        };
        if let Ok(input) = serde_json::from_str(&line)
            && tx.send(Event::Input(input)).is_err()
        {
            return;
        }
    }
    let _ = tx.send(Event::Eof);
}

fn run(mut app: App, receiver: Receiver<Event>, mut output: impl Write) -> io::Result<()> {
    let mut next_day_check = Instant::now();
    let mut started = false;
    loop {
        let mut responses = Vec::new();
        let mut dirty = match receiver.recv_timeout(if app.hotkey.is_some() {
            Duration::from_millis(40)
        } else {
            next_day_check
                .saturating_duration_since(Instant::now())
                .max(Duration::from_secs(1))
        }) {
            Ok(Event::Input(input)) => match input.ty.as_str() {
                "shutdown" => break,
                "hello" if !started => {
                    started = true;
                    app.update_day();
                    if app.state.shortcut_enabled {
                        app.assign_shortcut(
                            parse_shortcut(&app.state.shortcut).expect("normalized shortcut"),
                        );
                    }
                    true
                }
                "layout" if input.target == "tile" && input.width > 0. && input.height > 0. => {
                    app.width = input.width;
                    app.height = input.height;
                    true
                }
                "event" if started => app.control(input, &mut responses),
                "popup_close" | "page_close" if app.reset => {
                    app.reset = false;
                    true
                }
                _ => false,
            },
            Ok(Event::Translation {
                day,
                id,
                language,
                result,
            }) => app.translation_finished(day, id, language, result),
            Ok(Event::Eof) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => false,
        };
        if started && Instant::now() >= next_day_check {
            dirty |= app.update_day();
            next_day_check = Instant::now() + Duration::from_secs(15);
        }
        if let Some((hotkey, _)) = &app.hotkey {
            let count = hotkey.presses();
            if count > 0 {
                app.add_counts(count as u64);
                dirty = true;
            }
        }
        if started && dirty {
            for message in app.views() {
                writeln!(output, "{message}")?;
            }
        }
        for message in responses {
            writeln!(output, "{message}")?;
        }
        output.flush()?;
    }
    Ok(())
}

fn main() {
    let (tx, receiver) = mpsc::channel();
    thread::spawn({
        let tx = tx.clone();
        move || read_input(tx)
    });
    if let Err(error) = run(
        App::new(tx),
        receiver,
        io::BufWriter::new(io::stdout().lock()),
    ) && error.kind() != io::ErrorKind::BrokenPipe
    {
        eprintln!("Fenn connection failed: {error}");
    }
}
