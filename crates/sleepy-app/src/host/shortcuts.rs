//! 窗口内快捷键的纯逻辑模型: 动作、组合键、允许规则、冲突检测与存取。
//! 本模块不接主程序、不绘制界面、不读写偏好, 真实按键分发留给后续接线。

use std::collections::BTreeMap;

const FUNCTION_KEYS: [egui::Key; 12] = [
    egui::Key::F1,
    egui::Key::F2,
    egui::Key::F3,
    egui::Key::F4,
    egui::Key::F5,
    egui::Key::F6,
    egui::Key::F7,
    egui::Key::F8,
    egui::Key::F9,
    egui::Key::F10,
    egui::Key::F11,
    egui::Key::F12,
];

const RESERVED_KEYS: [egui::Key; 4] = [
    egui::Key::Escape,
    egui::Key::Tab,
    egui::Key::Enter,
    egui::Key::Space,
];

const TEXT_EDIT_KEYS: [egui::Key; 6] = [
    egui::Key::C,
    egui::Key::V,
    egui::Key::X,
    egui::Key::A,
    egui::Key::Z,
    egui::Key::Y,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ShortcutAction {
    PrevWeek,
    NextWeek,
    CurrentWeek,
    TabSchedule,
    TabToday,
    TabManage,
    TabMine,
    AddCourse,
    ImportSchedule,
}

pub const ALL_ACTIONS: [ShortcutAction; 9] = [
    ShortcutAction::PrevWeek,
    ShortcutAction::NextWeek,
    ShortcutAction::CurrentWeek,
    ShortcutAction::TabSchedule,
    ShortcutAction::TabToday,
    ShortcutAction::TabManage,
    ShortcutAction::TabMine,
    ShortcutAction::AddCourse,
    ShortcutAction::ImportSchedule,
];

impl ShortcutAction {
    pub fn id(self) -> &'static str {
        match self {
            Self::PrevWeek => "prev_week",
            Self::NextWeek => "next_week",
            Self::CurrentWeek => "current_week",
            Self::TabSchedule => "tab_schedule",
            Self::TabToday => "tab_today",
            Self::TabManage => "tab_manage",
            Self::TabMine => "tab_mine",
            Self::AddCourse => "add_course",
            Self::ImportSchedule => "import_schedule",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        ALL_ACTIONS.into_iter().find(|action| action.id() == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chord {
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: egui::Key,
}

impl Chord {
    pub fn to_text(self) -> String {
        let mut parts = Vec::new();
        if self.command {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        parts.push(self.key.name());
        parts.join("+")
    }

    pub fn parse(text: &str) -> Option<Self> {
        let segments: Vec<&str> = text.split('+').map(str::trim).collect();
        let (key_text, modifier_texts) = segments.split_last()?;
        let (mut command, mut shift, mut alt) = (false, false, false);
        for modifier in modifier_texts {
            match modifier.to_ascii_lowercase().as_str() {
                "ctrl" => command = true,
                "alt" => alt = true,
                "shift" => shift = true,
                _ => return None,
            }
        }
        let key = egui::Key::from_name(key_text)?;
        Some(Self {
            command,
            shift,
            alt,
            key,
        })
    }

    pub fn is_allowed(self) -> bool {
        if RESERVED_KEYS.contains(&self.key) {
            return false;
        }
        if self.command && !self.alt && TEXT_EDIT_KEYS.contains(&self.key) {
            return false;
        }
        if self.alt && self.key == egui::Key::F4 {
            return false;
        }
        self.command || self.alt || FUNCTION_KEYS.contains(&self.key)
    }
}

pub fn default_chord(action: ShortcutAction) -> Chord {
    let key = match action {
        ShortcutAction::PrevWeek => egui::Key::PageUp,
        ShortcutAction::NextWeek => egui::Key::PageDown,
        ShortcutAction::CurrentWeek => egui::Key::Home,
        ShortcutAction::TabSchedule => egui::Key::Num1,
        ShortcutAction::TabToday => egui::Key::Num2,
        ShortcutAction::TabManage => egui::Key::Num3,
        ShortcutAction::TabMine => egui::Key::Num4,
        ShortcutAction::AddCourse => egui::Key::N,
        ShortcutAction::ImportSchedule => egui::Key::I,
    };
    Chord {
        command: true,
        shift: false,
        alt: false,
        key,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutMap {
    bindings: BTreeMap<ShortcutAction, Option<Chord>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignError {
    NotAllowed,
    Conflict(ShortcutAction),
}

impl Default for ShortcutMap {
    fn default() -> Self {
        let bindings = ALL_ACTIONS
            .into_iter()
            .map(|action| (action, Some(default_chord(action))))
            .collect();
        Self { bindings }
    }
}

impl ShortcutMap {
    pub fn chord(&self, action: ShortcutAction) -> Option<Chord> {
        self.bindings.get(&action).copied().flatten()
    }

    pub fn assign(&mut self, action: ShortcutAction, chord: Chord) -> Result<(), AssignError> {
        if !chord.is_allowed() {
            return Err(AssignError::NotAllowed);
        }
        if let Some(owner) = self.owner_of(chord, action) {
            return Err(AssignError::Conflict(owner));
        }
        self.bindings.insert(action, Some(chord));
        Ok(())
    }

    pub fn clear(&mut self, action: ShortcutAction) {
        self.bindings.insert(action, None);
    }

    pub fn reset(&mut self, action: ShortcutAction) -> Result<(), AssignError> {
        let chord = default_chord(action);
        if let Some(owner) = self.owner_of(chord, action) {
            return Err(AssignError::Conflict(owner));
        }
        self.bindings.insert(action, Some(chord));
        Ok(())
    }

    pub fn reset_all(&mut self) {
        *self = Self::default();
    }

    pub fn is_default(&self) -> bool {
        ALL_ACTIONS
            .into_iter()
            .all(|action| self.chord(action) == Some(default_chord(action)))
    }

    pub fn to_json(&self) -> String {
        let changed: BTreeMap<&str, String> = ALL_ACTIONS
            .into_iter()
            .filter(|&action| self.chord(action) != Some(default_chord(action)))
            .map(|action| {
                let text = self.chord(action).map(Chord::to_text).unwrap_or_default();
                (action.id(), text)
            })
            .collect();
        serde_json::to_string(&changed).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn from_json(text: &str) -> Self {
        let Ok(serde_json::Value::Object(entries)) =
            serde_json::from_str::<serde_json::Value>(text)
        else {
            return Self::default();
        };
        let mut map = Self::default();
        for (id, value) in entries {
            let Some(action) = ShortcutAction::from_id(&id) else {
                continue;
            };
            let Some(value) = value.as_str() else {
                continue;
            };
            if value.is_empty() {
                map.clear(action);
                continue;
            }
            if let Some(chord) = Chord::parse(value).filter(|chord| chord.is_allowed()) {
                map.bindings.insert(action, Some(chord));
            }
        }
        map.drop_duplicates();
        map
    }

    fn owner_of(&self, chord: Chord, except: ShortcutAction) -> Option<ShortcutAction> {
        ALL_ACTIONS
            .into_iter()
            .find(|&other| other != except && self.chord(other) == Some(chord))
    }

    fn drop_duplicates(&mut self) {
        let mut seen: Vec<Chord> = Vec::new();
        for action in ALL_ACTIONS {
            let Some(chord) = self.chord(action) else {
                continue;
            };
            if seen.contains(&chord) {
                self.bindings.insert(action, None);
            } else {
                seen.push(chord);
            }
        }
    }
}

pub fn consume_pressed(map: &ShortcutMap, input: &mut egui::InputState) -> Option<ShortcutAction> {
    let (index, action) =
        input
            .events
            .iter()
            .enumerate()
            .find_map(|(index, event)| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => action_for(map, *key, *modifiers).map(|action| (index, action)),
                _ => None,
            })?;
    input.events.remove(index);
    Some(action)
}

fn action_for(
    map: &ShortcutMap,
    key: egui::Key,
    modifiers: egui::Modifiers,
) -> Option<ShortcutAction> {
    ALL_ACTIONS.into_iter().find(|&action| {
        map.chord(action).is_some_and(|chord| {
            chord.key == key
                && chord.command == modifiers.command
                && chord.shift == modifiers.shift
                && chord.alt == modifiers.alt
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn ctrl(key: egui::Key) -> Chord {
        Chord {
            command: true,
            shift: false,
            alt: false,
            key,
        }
    }

    fn key_event(
        key: egui::Key,
        command: bool,
        shift: bool,
        alt: bool,
        pressed: bool,
        repeat: bool,
    ) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat,
            modifiers: egui::Modifiers {
                alt,
                ctrl: command,
                shift,
                mac_cmd: false,
                command,
            },
        }
    }

    #[test]
    fn default_bindings_are_allowed_and_unique() {
        let chords: HashSet<Chord> = ALL_ACTIONS.into_iter().map(default_chord).collect();
        assert_eq!(chords.len(), ALL_ACTIONS.len());
        for action in ALL_ACTIONS {
            assert!(default_chord(action).is_allowed(), "{action:?}");
        }
        assert!(ShortcutMap::default().is_default());
    }

    #[test]
    fn action_ids_round_trip() {
        for action in ALL_ACTIONS {
            assert_eq!(ShortcutAction::from_id(action.id()), Some(action));
        }
        assert_eq!(ShortcutAction::from_id("unknown"), None);
    }

    #[test]
    fn chord_text_round_trips() {
        for action in ALL_ACTIONS {
            let chord = default_chord(action);
            assert_eq!(Chord::parse(&chord.to_text()), Some(chord));
        }
        let full = Chord {
            command: true,
            shift: true,
            alt: true,
            key: egui::Key::F5,
        };
        assert_eq!(full.to_text(), "Ctrl+Alt+Shift+F5");
        assert_eq!(Chord::parse(&full.to_text()), Some(full));
        assert_eq!(ctrl(egui::Key::N).to_text(), "Ctrl+N");
    }

    #[test]
    fn parse_accepts_case_insensitive_modifiers() {
        let chord = Chord {
            command: true,
            shift: true,
            alt: false,
            key: egui::Key::K,
        };
        assert_eq!(Chord::parse("ctrl+SHIFT+K"), Some(chord));
    }

    #[test]
    fn parse_rejects_invalid_text() {
        for text in ["", "Ctrl", "Ctrl+Foo", "Ctrl+Shift", "Foo+K"] {
            assert_eq!(Chord::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn is_allowed_applies_reserved_and_editing_rules() {
        let bare_k = Chord {
            command: false,
            shift: false,
            alt: false,
            key: egui::Key::K,
        };
        assert!(!bare_k.is_allowed());
        for key in [
            egui::Key::C,
            egui::Key::V,
            egui::Key::X,
            egui::Key::A,
            egui::Key::Z,
            egui::Key::Y,
        ] {
            assert!(!ctrl(key).is_allowed(), "{key:?}");
        }
        assert!(!ctrl(egui::Key::Escape).is_allowed());
        assert!(!ctrl(egui::Key::Tab).is_allowed());
        let ctrl_alt_c = Chord {
            command: true,
            shift: false,
            alt: true,
            key: egui::Key::C,
        };
        assert!(ctrl_alt_c.is_allowed());
        let alt_f4 = Chord {
            command: false,
            shift: false,
            alt: true,
            key: egui::Key::F4,
        };
        assert!(!alt_f4.is_allowed());
        let f5 = Chord {
            command: false,
            shift: false,
            alt: false,
            key: egui::Key::F5,
        };
        assert!(f5.is_allowed());
    }

    #[test]
    fn assign_reports_conflict_and_keeps_bindings() {
        let mut map = ShortcutMap::default();
        let before = map.clone();
        assert_eq!(
            map.assign(
                ShortcutAction::TabToday,
                default_chord(ShortcutAction::TabSchedule)
            ),
            Err(AssignError::Conflict(ShortcutAction::TabSchedule))
        );
        assert_eq!(map, before);
        assert_eq!(
            map.assign(
                ShortcutAction::TabToday,
                default_chord(ShortcutAction::TabToday)
            ),
            Ok(())
        );
        assert_eq!(map, before);
        assert_eq!(
            map.assign(ShortcutAction::PrevWeek, ctrl(egui::Key::C)),
            Err(AssignError::NotAllowed)
        );
        assert_eq!(map, before);
    }

    #[test]
    fn reset_reports_conflict_when_default_is_taken() {
        let mut map = ShortcutMap::default();
        map.clear(ShortcutAction::TabToday);
        assert_eq!(
            map.assign(ShortcutAction::AddCourse, ctrl(egui::Key::Num2)),
            Ok(())
        );
        assert_eq!(
            map.reset(ShortcutAction::TabToday),
            Err(AssignError::Conflict(ShortcutAction::AddCourse))
        );
        assert_eq!(map.chord(ShortcutAction::TabToday), None);
    }

    #[test]
    fn clear_then_json_round_trips() {
        let mut map = ShortcutMap::default();
        map.clear(ShortcutAction::PrevWeek);
        assert_eq!(map.chord(ShortcutAction::PrevWeek), None);
        assert!(!map.is_default());
        let json = map.to_json();
        assert_eq!(json, r#"{"prev_week":""}"#);
        assert_eq!(ShortcutMap::from_json(&json), map);
        assert_eq!(map.reset(ShortcutAction::PrevWeek), Ok(()));
        assert!(map.is_default());
    }

    #[test]
    fn from_json_bad_input_returns_default() {
        assert_eq!(ShortcutMap::from_json("not json"), ShortcutMap::default());
        assert_eq!(ShortcutMap::from_json("[1,2]"), ShortcutMap::default());
    }

    #[test]
    fn from_json_ignores_unknown_and_invalid_values() {
        let json = r#"{"nope":"Ctrl+K","tab_mine":"K","add_course":"Ctrl+C","prev_week":5}"#;
        assert_eq!(ShortcutMap::from_json(json), ShortcutMap::default());
    }

    #[test]
    fn from_json_keeps_first_of_duplicate_keys() {
        let map = ShortcutMap::from_json(r#"{"next_week":"Ctrl+PageUp"}"#);
        assert_eq!(
            map.chord(ShortcutAction::PrevWeek),
            Some(ctrl(egui::Key::PageUp))
        );
        assert_eq!(map.chord(ShortcutAction::NextWeek), None);
    }

    #[test]
    fn consume_pressed_removes_matched_event() {
        let map = ShortcutMap::default();
        let mut input = egui::InputState::default();
        input.events = vec![
            key_event(egui::Key::Num1, true, true, false, true, false),
            key_event(egui::Key::Num1, true, false, false, true, false),
        ];
        assert_eq!(
            consume_pressed(&map, &mut input),
            Some(ShortcutAction::TabSchedule)
        );
        assert_eq!(input.events.len(), 1);
        assert!(matches!(
            &input.events[0],
            egui::Event::Key { modifiers, .. } if modifiers.shift
        ));
    }

    #[test]
    fn consume_pressed_ignores_extra_modifiers_repeat_and_release() {
        let map = ShortcutMap::default();
        let mut input = egui::InputState::default();
        input.events = vec![
            key_event(egui::Key::Num1, true, true, false, true, false),
            key_event(egui::Key::Num1, true, false, false, true, true),
            key_event(egui::Key::Num1, true, false, false, false, false),
        ];
        assert_eq!(consume_pressed(&map, &mut input), None);
        assert_eq!(input.events.len(), 3);
    }

    #[test]
    fn consume_pressed_skips_cleared_binding() {
        let mut map = ShortcutMap::default();
        map.clear(ShortcutAction::TabSchedule);
        let mut input = egui::InputState::default();
        input.events = vec![key_event(egui::Key::Num1, true, false, false, true, false)];
        assert_eq!(consume_pressed(&map, &mut input), None);
        assert_eq!(input.events.len(), 1);
    }
}
