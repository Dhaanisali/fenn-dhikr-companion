use crate::{App, MODIFIERS};
use serde_json::{Value, json};

macro_rules! node {
    ($kind:expr, $($fields:tt)*) => { json!({"type":$kind,$($fields)*}) };
}

fn text(label: impl AsRef<str>, size: &str, color: &str, bold: bool) -> Value {
    node!("text", "text":label.as_ref(),"size":size,"color":color,"bold":bold)
}

fn wrapped(label: impl AsRef<str>, size: &str, color: &str, bold: bool) -> Value {
    let mut value = text(label, size, color, bold);
    value["wrap"] = true.into();
    value
}

fn icon(name: &str, color: &str, size: u32) -> Value {
    node!("icon", "icon":name,"color":color,"size":size)
}

fn spacer() -> Value {
    json!({"type":"spacer"})
}

fn section(name: &str, glyph: &str, color: &str, trailing: Option<Value>) -> Value {
    let mut children = vec![
        icon(glyph, color, 18),
        text(name, "body", "text", true),
        spacer(),
    ];
    children.extend(trailing);
    row(children)
}

fn row(children: Vec<Value>) -> Value {
    node!("row", "children":children,"gap":8,"align":"center")
}

fn column(children: Vec<Value>, gap: u32) -> Value {
    node!("column", "children":children,"gap":gap)
}

fn card(children: Vec<Value>) -> Value {
    node!("card", "children":children,"gap":8,"padding":12)
}

fn grid(left: Value, right: Value, gap: u32) -> Value {
    node!("grid", "columns":2,"gap":gap,"children":[left,right])
}

fn button(id: &str, label: impl AsRef<str>, glyph: &str, primary: bool, fill: bool) -> Value {
    let mut value = node!("button", "id":id,"label":label.as_ref(),"primary":primary);
    if !glyph.is_empty() {
        value["icon"] = glyph.into();
    }
    if fill {
        value["width"] = 0.into();
    }
    value
}

fn toggle(id: &str, label: &str, enabled: bool) -> Value {
    node!("toggle", "id":id,"label":label,"value":enabled)
}

fn progress(value: f64, color: &str, width: Option<u32>) -> Value {
    let mut result = node!("progress", "value":value,"color":color);
    if let Some(width) = width {
        result["width"] = width.into();
    }
    result
}

fn ring(value: f64, size: f64, color: &str, label: Option<String>) -> Value {
    let mut result = node!("ring", "value":value,"size":size,"color":color);
    if let Some(label) = label {
        result["label"] = label.into();
    }
    result
}

fn mono(label: impl AsRef<str>, size: &str, color: &str, bold: bool) -> Value {
    let mut value = text(label, size, color, bold);
    value["mono"] = true.into();
    value
}

struct Counter<'a> {
    phrase: &'a [String; 3],
    count: u64,
    goal: u64,
    progress: f64,
    color: &'static str,
    paint: &'static str,
    complete: bool,
    total: String,
}

impl Counter<'_> {
    fn count_label(&self) -> String {
        if self.count < 100_000 {
            self.count.to_string()
        } else {
            format!("{:.1e}", self.count as f64)
        }
    }

    fn tooltip(&self) -> &'static str {
        if self.complete {
            "Start a new round"
        } else {
            "Add one count · Space or Enter"
        }
    }

    fn glyph(&self) -> &'static str {
        if self.complete {
            "arrow-clockwise"
        } else {
            "plus"
        }
    }
}

impl App {
    fn counter(&self) -> Counter<'_> {
        let (phrase, count, goal) = self.current();
        let progress = if goal == 0 {
            0.0
        } else {
            (count as f64 / goal as f64).min(1.0)
        };
        let complete = self.state.guided && self.state.steps == 100;
        let color = if progress == 1. {
            "green"
        } else if self.state.guided {
            "purple"
        } else {
            "teal"
        };
        let paint = if complete {
            "#22633D"
        } else if self.state.guided {
            "#6343A6"
        } else {
            "#07685F"
        };
        let total = if goal == 0 {
            count.to_string()
        } else {
            format!("{count}/{goal}")
        };
        Counter {
            phrase,
            count,
            goal,
            progress,
            color,
            paint,
            complete,
            total,
        }
    }

    fn goal_picker(&self) -> Value {
        let mut x = 0;
        let mut shapes = Vec::new();
        for goal in &self.content.goals {
            let selected = self.state.goal == goal.goal;
            let mut rect = node!("rect", "x":x+1,"y":1,"w":goal.width-2,"h":24,"radius":12,
                "fill":if selected { &goal.active } else { &goal.shade });
            if selected {
                rect["stroke"] = goal.tint.clone().into();
                rect["width"] = 2.into();
            }
            shapes.push(rect);
            shapes.push(node!("text", "x":x as f64 + f64::from(goal.width)/2.,"y":13,
                "text":if selected { format!("✓ {}",goal.label) } else { goal.label.clone() },
                "anchor":"center","size":11,"bold":selected,"color":if selected {"#FFFFFF"} else {&goal.tint}));
            x += goal.width + 5;
        }
        let label = self
            .content
            .goals
            .iter()
            .find(|goal| goal.goal == self.state.goal)
            .map_or("", |goal| goal.label.as_str());
        node!("canvas", "id":"goal:pick","width":x-5,"height":26,
            "tooltip":format!("Choose a goal · {label} selected"),"shapes":shapes)
    }

    fn counter_card(&self, compact: bool, c: &Counter<'_>) -> Value {
        let summary = if self.state.guided {
            Some(text(
                format!("{}/100 total", self.state.steps),
                "small",
                "dim",
                false,
            ))
        } else if !compact {
            Some(self.goal_picker())
        } else {
            None
        };
        let width = if compact { 54 } else { 60 };
        let height = if compact { 48 } else { 54 };
        let count_button = node!("canvas", "id":"plus","width":width,"height":height,
        "keys":true,"tooltip":c.tooltip(),"shapes":[
            node!("rect", "x":1,"y":1,"w":width-2,"h":height-2,"radius":12,
                "fill":c.paint,"stroke":c.color,"width":1),
            node!("text", "x":width/2,"y":height/2,"text":if c.complete {"↻"} else {"+1"},
                "size":22,"anchor":"center","bold":true,"color":"#FFFFFF")
        ]);
        let count_caption = if c.goal == 0 {
            "Count".into()
        } else if c.progress == 1. {
            "Goal reached".into()
        } else {
            format!("Goal {}", c.goal)
        };
        let mut number = mono(
            c.count_label(),
            if compact { "title" } else { "big" },
            c.color,
            true,
        );
        number["tooltip"] = if c.goal == 0 {
            c.count.to_string()
        } else {
            format!("{} of {}", c.count, c.goal)
        }
        .into();
        let mut display = vec![number, text(count_caption, "small", "dim", false)];
        if c.goal != 0 {
            display.push(progress(c.progress, c.color, Some(46)));
        }
        let mut phrase = column(
            vec![
                text(
                    &c.phrase[0],
                    if compact { "body" } else { "title" },
                    "text",
                    true,
                ),
                text(&c.phrase[1], "title", c.color, false),
            ],
            7,
        );
        phrase["justify"] = "center".into();
        let hero = grid(
            phrase,
            row(vec![column(display, 4), spacer(), count_button]),
            12,
        );
        let mut contents = vec![
            section("Dhikr counter", "moon-stars", c.color, summary),
            hero,
        ];
        if self.reset {
            contents.extend([
                text("Reset this count to zero?", "small", "orange", false),
                grid(
                    button("reset:cancel", "Cancel", "x", false, true),
                    button("reset:confirm", "Confirm reset", "check", false, true),
                    8,
                ),
            ]);
        } else {
            let mut undo = button("minus", "Undo", "minus", false, true);
            undo["tooltip"] = "Undo one count".into();
            contents.push(grid(
                undo,
                button("reset:ask", "Reset", "arrow-counter-clockwise", false, true),
                8,
            ));
        }
        card(contents)
    }

    fn options(&self) -> Value {
        let mode = |guided, name, detail, glyph, color, id| {
            let selected = self.state.guided == guided;
            card(vec![
                section(name, glyph, color, None),
                wrapped(detail, "small", "dim", false),
                button(
                    id,
                    if selected {
                        "Active mode"
                    } else {
                        "Switch mode"
                    },
                    if selected {
                        "check-circle"
                    } else {
                        "arrow-right"
                    },
                    selected,
                    true,
                ),
            ])
        };
        let mut contents = vec![grid(
            mode(
                false,
                "Free count",
                "Pick a phrase and goal",
                "sliders-horizontal",
                "teal",
                "mode:free",
            ),
            mode(
                true,
                "33–33–34",
                "Three guided phases",
                "list-checks",
                "purple",
                "mode:guided",
            ),
            8,
        )];
        if self.state.guided {
            contents.push(wrapped(
                "33 SubhanAllah · 33 Alhamdulillah · 34 Allahu Akbar",
                "body",
                "dim",
                false,
            ));
        } else {
            let (label, icon) = if self.phrase_picker {
                ("Close phrase picker", "caret-up")
            } else {
                ("Change dhikr phrase", "caret-down")
            };
            contents.push(button("phrase:toggle", label, icon, false, true));
            if self.phrase_picker {
                let items: Vec<_> = self
                    .content
                    .phrases
                    .iter()
                    .enumerate()
                    .map(|(index, p)| {
                        json!({"id":format!("phrase:{index}"),"title":p[0],"subtitle":p[2],
                        "trailing":p[1],"selected":index==self.state.phrase})
                    })
                    .collect();
                contents.push(node!("list", "items":items));
            }
        }
        card(contents)
    }

    fn language_name(&self) -> &str {
        self.content
            .languages
            .iter()
            .find(|(code, _)| code == &self.state.language)
            .map_or("English", |(_, name)| name.as_str())
    }

    fn language_picker(&self) -> Value {
        let icon = if self.language_picker {
            "caret-up"
        } else {
            "translate"
        };
        let mut contents = vec![button(
            "language:toggle",
            format!("Translation · {}", self.language_name()),
            icon,
            false,
            true,
        )];
        if self.language_picker {
            let items: Vec<_> = self.content.languages.iter().map(|(code, title)| {
                json!({"id":format!("language:{code}"),"title":title,"selected":code==&self.state.language})
            }).collect();
            contents.push(node!("list", "items":items));
        }
        card(contents)
    }

    fn reading_card(&self, full: bool) -> Value {
        let [_, title, _, excerpt, arabic_excerpt] = self.reading();
        let arabic = full.then(|| self.cached("ar")).flatten();
        let translation = full.then(|| self.cached(&self.state.language)).flatten();
        let pending = full
            && self
                .pending
                .contains(&(self.day, self.state.language.clone()));
        let mut contents = vec![
            section("Hadith of the day", "book-open", "yellow", None),
            wrapped(title, "title", "text", true),
            text(
                if arabic.is_some() {
                    "Original Arabic"
                } else {
                    "Arabic excerpt"
                },
                "small",
                "yellow",
                true,
            ),
            wrapped(
                arabic.map_or_else(|| format!("«{arabic_excerpt}»"), |entry| entry.text.clone()),
                "title",
                "text",
                false,
            ),
            json!({"type":"divider"}),
            text(
                if translation.is_some() {
                    self.language_name()
                } else {
                    "English excerpt"
                },
                "small",
                "dim",
                true,
            ),
            wrapped(
                translation.map_or_else(|| format!("“{excerpt}”"), |entry| entry.text.clone()),
                "body",
                "text",
                false,
            ),
        ];
        if full && self.state.language != "en" && translation.is_none() {
            let name = self.language_name();
            contents.push(wrapped(
                if pending {
                    format!("Loading {name}…")
                } else {
                    format!("Couldn’t load {name}. Open the source or try again.")
                },
                "small",
                "dim",
                false,
            ));
        }
        let credit = translation
            .filter(|entry| !entry.citation.is_empty())
            .map_or_else(
                || "HadeethEnc".into(),
                |entry| format!("{} · HadeethEnc", entry.citation),
            );
        contents.push(wrapped(credit, "small", "dim", false));
        contents.push(button(
            if full { "source" } else { "source:excerpt" },
            "Read on HadeethEnc",
            "arrow-square-out",
            false,
            false,
        ));
        if full && !pending && translation.is_none() {
            contents.push(button(
                "reading:retry",
                "Retry translation",
                "arrow-clockwise",
                false,
                false,
            ));
        }
        card(contents)
    }

    fn settings(&self) -> Vec<Value> {
        let active = self.hotkey.is_some();
        let status = if !self.state.shortcut_enabled {
            "Off"
        } else if active {
            "Active"
        } else {
            "Inactive"
        };
        let mut x = 0;
        let mut keycaps = Vec::new();
        for key in self.state.shortcut.split('+') {
            let width = key.len() * 8 + 20;
            keycaps.push(node!("rect", "x":x+1,"y":1,"w":width-2,"h":30,"radius":7,
                "fill":"#372653","stroke":"#A988E0","width":1));
            keycaps.push(node!("text", "x":x+width/2,"y":16,"text":key,"size":13,"bold":true,"anchor":"center","color":"#FFFFFF"));
            x += width + 6;
        }
        let mut editor: Vec<_> = MODIFIERS
            .iter()
            .map(|(name, bit)| {
                let enabled = self.draft_modifiers & bit != 0;
                button(
                    &format!("shortcut:modifier:{}", name.to_ascii_lowercase()),
                    name,
                    if enabled { "check" } else { "" },
                    enabled,
                    false,
                )
            })
            .collect();
        editor.extend([
            node!("input", "id":"shortcut:key","value":self.draft_key,"hint":"Key","width":64,"live":true,"tooltip":"Letter, number, or F1–F12"),
            spacer(),
        ]);
        let mut shortcuts = vec![
            section(
                "Global count shortcut",
                "keyboard",
                "purple",
                Some(text(
                    status,
                    "small",
                    if active { "green" } else { "dim" },
                    true,
                )),
            ),
            row(vec![
                node!("canvas", "width":x-6,"height":32,"shapes":keycaps,"tooltip":self.state.shortcut),
                spacer(),
                toggle(
                    "setting:shortcutEnabled",
                    "Enabled",
                    self.state.shortcut_enabled,
                ),
            ]),
            json!({"type":"divider"}),
            text("Edit shortcut", "small", "text", true),
            row(editor),
        ];
        if !self.shortcut_status.is_empty() {
            shortcuts.push(wrapped(&self.shortcut_status, "small", "orange", false));
        }
        shortcuts.push(button(
            "shortcut:apply",
            "Apply shortcut",
            "check",
            true,
            true,
        ));
        vec![
            card(vec![
                section("Controls and display", "gear", "teal", None),
                toggle(
                    "setting:taskbar",
                    "Show on Fenn’s taskbar",
                    self.state.taskbar,
                ),
                toggle(
                    "setting:quickCount",
                    "Show +1 on wide and large notch tiles",
                    self.state.quick_count,
                ),
            ]),
            card(shortcuts),
            button("nav:counter", "Back to counter", "arrow-left", false, true),
        ]
    }

    fn tile(&self, c: &Counter<'_>) -> Value {
        if self.width >= 88. && self.height >= 88. {
            let mut display = column(
                vec![
                    ring(
                        c.progress,
                        if self.state.quick_count { 43. } else { 57. },
                        c.color,
                        (c.count < 10000).then(|| c.count.to_string()),
                    ),
                    mono(&c.total, "small", c.color, true),
                ],
                3,
            );
            display["align"] = "center".into();
            let mut children = vec![display];
            if self.state.quick_count {
                let width = self.width.min(108.);
                children.push(node!("canvas", "id":"tile:plus","width":width,"height":29,"tooltip":c.tooltip(),"shapes":[
                    node!("rect", "x":1,"y":1,"w":width-2.,"h":27,"radius":10,"fill":c.paint,"stroke":c.color,"width":1),
                    node!("circle", "x":16,"y":14.5,"r":9,"fill":"#FFFFFF2B"),
                    icon_shape(16.,14.5,c.glyph(),12),
                    node!("text", "x":(width+24.)/2.,"y":14.5,"text":if c.complete {"New round"} else {"Count"},
                        "size":12,"anchor":"center","color":"#FFFFFF","bold":true)
                ]));
            }
            return node!("column", "children":children,"gap":5,"align":"center","justify":"center");
        }
        if self.width >= 90. && self.height >= 30. {
            let height = self.height.min(36.);
            let center = height / 2.;
            let split = self.width - 30.;
            let track = if self.state.quick_count {
                split
            } else {
                self.width
            } - 16.;
            let label = if c.total.len() > 10 {
                format!("{:.1e}", c.count as f64)
            } else {
                c.total.clone()
            };
            let mut shapes = vec![
                node!("text", "x":8,"y":center-4.,"text":label,"size":15,"color":"text","bold":true),
                node!("rect", "x":8,"y":center+8.,"w":track,"h":3,"radius":1.5,"fill":"faint"),
            ];
            if c.progress > 0. {
                shapes.push(node!("rect", "x":8,"y":center+8.,"w":(track*c.progress).max(2.),"h":3,"radius":1.5,"fill":c.color));
            }
            if self.state.quick_count {
                shapes.extend([
                    node!("rect", "x":split+2.,"y":center-13.,"w":26,"h":26,"radius":8,"fill":c.paint,"stroke":c.color,"width":1),
                    icon_shape(split+15., center, c.glyph(), 15),
                ]);
            }
            let tip = if self.state.quick_count {
                format!("Dhikr · {} · {}", c.total, c.tooltip())
            } else {
                format!("Dhikr · {}", c.total)
            };
            return node!("canvas", "id":"tile:strip","width":self.width,"height":height,"shapes":shapes,"tooltip":tip);
        }
        ring(
            c.progress,
            self.width.min(self.height).clamp(12., 30.),
            c.color,
            (c.count < 100).then(|| c.count.to_string()),
        )
    }

    pub fn views(&self) -> Vec<Value> {
        let c = self.counter();
        let [_, title, _, excerpt, arabic] = self.reading();
        let contents = match self.page {
            "settings" => self.settings(),
            "reading" => vec![
                self.language_picker(),
                self.reading_card(true),
                button("nav:counter", "Back to counter", "arrow-left", false, true),
            ],
            _ => vec![
                self.counter_card(false, &c),
                self.options(),
                button(
                    "nav:reading",
                    "Next · Hadith of the day",
                    "arrow-right",
                    false,
                    true,
                ),
                node!("column", "children":[wrapped(&self.calendar, "small", "dim", false)],"align":"center","gap":0),
            ],
        };
        let inner = node!("column", "children":contents,"gap":10,"justify":"start");
        let view = node!("column", "children":[row(vec![inner,node!("spacer", "size":10)])],
            "scroll":true,"justify":"start","id":format!("dhikr:{}",self.page),"gap":8);
        let mut messages = vec![
            node!("tile", "view":self.tile(&c)),
            node!("page", "view":view,"actions":[
                {"id":"nav:settings","icon":"gear","tooltip":"Dhikr settings"},
                {"id":"nav:reading","icon":"book-open","tooltip":"Hadith of the day"},
                {"id":"nav:counter","icon":"moon-stars","tooltip":"Dhikr counter"}
            ]),
        ];
        if !self.state.taskbar {
            messages.push(node!("bar", "segments":[]));
            return messages;
        }
        let caption = if c.progress == 1. {
            format!("{} · Complete", c.total)
        } else {
            c.total.clone()
        };
        messages.extend([
            node!("bar", "segments":[
                {"text":c.total,"sub":"Dhikr","icon":"moon-stars","color":c.color,"ring":c.progress},
                {"text":"","icon":"book-open","color":"yellow"}
            ],"tooltip":format!("{} · {caption} · Today’s hadith: {title}",c.phrase[0]),"menu":self.content.menu),
            node!("preview", "view":column(vec![
                card(vec![section("Dhikr counter","moon-stars",c.color,Some(mono(&c.total,"title",c.color,true))),
                    wrapped(&c.phrase[0],"body","text",false), progress(c.progress,c.color,None)]),
                card(vec![section("Hadith of the day","book-open","yellow",None),
                    wrapped(title,"title","yellow",true), wrapped(arabic,"body","yellow",false),
                    wrapped(format!("“{excerpt}”"),"body","text",false),text("HadeethEnc","small","dim",false)]),
                node!("spacer", "size":14)
            ],8)),
            node!("popup", "title":"Dhikr Companion","view":column(vec![
                self.counter_card(true,&c), self.reading_card(false),
                button("open:counter","Open in notch","arrow-up-right",false,false)
            ],10)),
        ]);
        messages
    }
}

fn icon_shape(x: f64, y: f64, glyph: &str, size: u32) -> Value {
    node!("icon", "x":x,"y":y,"icon":glyph,"size":size,"color":"#FFFFFF")
}
