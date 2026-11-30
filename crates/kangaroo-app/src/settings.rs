use gpui::prelude::*;
use gpui::{
    App, Context, Entity, FocusHandle, KeyBinding, KeyDownEvent, Keystroke, OperatingSystem,
    Render, Subscription, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::radio::{Radio, RadioGroup};
use gpui_component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use kangaroo_protocol::Command;
use serde_json::{Value, json};

use crate::{AppView, CloseSettings, FocusSearch, ScanNow, theme::Tint, tokens, widgets};

const DASHBOARD: &str = "Dashboard";
const LABELS: [&str; 2] = ["Scan now", "Filter postings"];
const DEFAULTS: [&str; 2] = ["cmd-r", "cmd-f"];

#[derive(PartialEq, Eq)]
pub(crate) struct Shortcuts([String; 2]);

impl Default for Shortcuts {
    fn default() -> Self {
        Self(DEFAULTS.map(str::to_owned))
    }
}

impl Shortcuts {
    pub(crate) fn from_settings(settings: &Value) -> Self {
        let Some(keys) = settings.get("shortcuts").and_then(Value::as_array) else {
            return Self::default();
        };
        match keys.as_slice() {
            [Value::String(scan), Value::String(filter)]
                if scan != filter && valid_shortcut(scan, 0) && valid_shortcut(filter, 1) =>
            {
                Self([scan.clone(), filter.clone()])
            }
            _ => Self::default(),
        }
    }

    pub(crate) fn install(&self, previous: Option<&Self>, cx: &mut App) {
        use gpui::Action as _;

        let context = std::rc::Rc::new(
            gpui::KeyBindingContextPredicate::parse(DASHBOARD).expect("valid dashboard context"),
        );
        let load = |key: &str, action: Box<dyn gpui::Action>| {
            KeyBinding::load(key, action, Some(context.clone()), false, None, cx)
                .expect("validated shortcut")
        };
        let mut bindings = Vec::new();
        if let Some(previous) = previous {
            bindings.extend([
                load(
                    &previous.0[0],
                    Box::new(gpui::Unbind(ScanNow.name().into())),
                ),
                load(
                    &previous.0[1],
                    Box::new(gpui::Unbind(FocusSearch.name().into())),
                ),
            ]);
        }
        bindings.extend([
            load(&self.0[0], Box::new(ScanNow)),
            load(&self.0[1], Box::new(FocusSearch)),
        ]);
        cx.bind_keys(bindings);
    }
}

fn valid_shortcut(binding: &str, row: usize) -> bool {
    if binding == DEFAULTS[row] {
        return true;
    }
    // Keep familiar macOS commands and plain typing available.
    let Some(key) = binding.strip_prefix("cmd-shift-").or_else(|| {
        binding
            .strip_prefix("alt-cmd-shift-")
            .or_else(|| binding.strip_prefix("alt-cmd-"))
    }) else {
        return false;
    };
    key.len() == 1
        && key
            .bytes()
            .all(|key| key.is_ascii_lowercase() || key.is_ascii_digit())
}

#[derive(Default)]
pub(crate) enum ProviderSave {
    #[default]
    Idle,
    Saving,
    Saved,
    Failed,
}

pub(crate) struct SettingsView {
    focus: FocusHandle,
    dashboard: Entity<AppView>,
    api_key: Entity<InputState>,
    recording: Option<usize>,
    shortcut_error: Option<&'static str>,
    _subscription: Subscription,
    _provider_input: Subscription,
}

impl SettingsView {
    pub(crate) fn new(
        dashboard: Entity<AppView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let api_key = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("API key")
                .masked(true)
        });
        let provider_input = cx.observe(&api_key, |_, _, cx| cx.notify());
        let subscription = cx.observe(&dashboard, |_, _, cx| cx.notify());
        Self {
            focus,
            dashboard,
            api_key,
            recording: None,
            shortcut_error: None,
            _subscription: subscription,
            _provider_input: provider_input,
        }
    }

    fn save_provider(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.api_key.read(cx).value();
        let key = value.trim();
        if key.is_empty() {
            return;
        }
        let sent = self.dashboard.update(cx, |dashboard, cx| {
            if matches!(dashboard.provider_save, ProviderSave::Saving) {
                return false;
            }
            let sent = dashboard
                .commands
                .send(Command::SaveDeepSeekKey { key: key.into() })
                .is_ok();
            dashboard.provider_save = if sent {
                ProviderSave::Saving
            } else {
                ProviderSave::Failed
            };
            cx.notify();
            sent
        });
        if sent {
            self.api_key
                .update(cx, |state, cx| state.set_value("", window, cx));
        }
    }

    fn save_shortcuts(&mut self, shortcuts: Shortcuts, cx: &mut Context<Self>) {
        let values = json!({ "shortcuts": shortcuts.0 });
        self.dashboard.update(cx, |dashboard, cx| {
            dashboard.save_preferences(values);
            dashboard.apply_shortcuts(shortcuts, cx);
        });
        self.recording = None;
        self.shortcut_error = None;
        cx.notify();
    }

    fn record_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.recording else { return };
        if !self.focus.is_focused(window) {
            self.recording = None;
            cx.notify();
            return;
        }
        if event.keystroke.key == "tab" || event.keystroke.unparse(OperatingSystem::Mac) == "cmd-w"
        {
            self.recording = None;
            self.shortcut_error = None;
            cx.notify();
            return;
        }
        cx.stop_propagation();
        window.prevent_default();
        if event.is_held {
            return;
        }
        if event.keystroke.key == "escape" {
            self.recording = None;
            self.shortcut_error = None;
        } else {
            let key = event.keystroke.unparse(OperatingSystem::Mac);
            let mut keys = self.dashboard.read(cx).shortcuts.0.clone();
            if !valid_shortcut(&key, row) {
                self.shortcut_error = Some("Use ⌘ with ⇧ or ⌥ and a letter or number.");
            } else if key == keys[1 - row] {
                self.shortcut_error = Some("That shortcut is already assigned.");
            } else {
                keys[row] = key;
                self.save_shortcuts(Shortcuts(keys), cx);
            }
        }
        cx.notify();
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dashboard = self.dashboard.read(cx);
        let active = dashboard.tint;
        let enabled = dashboard
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.briefs_enabled);
        let saving = matches!(dashboard.provider_save, ProviderSave::Saving);
        let (provider_status, provider_color) = match dashboard.provider_save {
            ProviderSave::Saving => ("Saving to Keychain…", cx.theme().muted_foreground),
            ProviderSave::Saved => ("API key saved to Keychain.", cx.theme().success),
            ProviderSave::Failed => ("Couldn’t save the API key. Try again.", cx.theme().danger),
            ProviderSave::Idle if enabled => (
                "A DeepSeek credential is configured.",
                cx.theme().muted_foreground,
            ),
            ProviderSave::Idle => (
                "Enter your DeepSeek API key to generate briefs.",
                cx.theme().muted_foreground,
            ),
        };
        let keys = dashboard.shortcuts.0.clone();
        let has_key = !self.api_key.read(cx).value().trim().is_empty();
        let appearance = RadioGroup::horizontal("appearance")
            .selected_index(Some(usize::from(active == Tint::Dark)))
            .child(Radio::new("light").label("Light"))
            .child(Radio::new("dark").label("Dark"))
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                let tint = if *index == 0 { Tint::Light } else { Tint::Dark };
                this.dashboard
                    .update(cx, |dashboard, cx| dashboard.set_tint(tint, cx));
            }));
        let provider = v_flex()
            .gap_2()
            .child(div().child("DeepSeek"))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.api_key)
                                .aria_label("DeepSeek API key")
                                .disabled(saving),
                        ),
                    )
                    .child(
                        Button::new("save-provider")
                            .small()
                            .primary()
                            .label("Save API Key")
                            .disabled(saving || !has_key)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.save_provider(window, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(tokens::type_size::caption())
                    .text_color(provider_color)
                    .child(provider_status),
            );
        let shortcut_rows: Vec<_> = keys
            .iter()
            .enumerate()
            .map(|(row, key)| {
                let label = if self.recording == Some(row) {
                    "Press shortcut…".to_owned()
                } else {
                    Keystroke::parse_with_os(key, OperatingSystem::Mac)
                        .map(|key| key.display(OperatingSystem::Mac).to_string())
                        .unwrap_or_else(|_| key.clone())
                };
                h_flex()
                    .justify_between()
                    .gap_2()
                    .child(div().child(LABELS[row]))
                    .child(
                        Button::new(("record-shortcut", row))
                            .small()
                            .outline()
                            .label(label)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.recording = Some(row);
                                this.shortcut_error = None;
                                this.focus.focus(window, cx);
                                cx.notify();
                            })),
                    )
            })
            .collect();

        v_flex()
            .id("settings")
            .key_context("Settings")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::record_key))
            .size_full()
            .overflow_y_scroll()
            .p_5()
            .gap_4()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .font_family(cx.theme().font_family.clone())
            .on_action(|_: &CloseSettings, window, _| window.remove_window())
            .child(group("Appearance", cx).child(appearance))
            .child(group("LLM Provider", cx).child(provider))
            .child(
                group("Keyboard Shortcuts", cx)
                    .children(shortcut_rows)
                    .when_some(self.shortcut_error, |view, error| {
                        view.child(div().text_color(cx.theme().danger).child(error))
                    })
                    .child(
                        Button::new("reset-shortcuts")
                            .small()
                            .outline()
                            .label("Restore Defaults")
                            .disabled(keys == DEFAULTS && self.recording.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.save_shortcuts(Shortcuts::default(), cx)
                            })),
                    ),
            )
    }
}

fn group(label: &'static str, cx: &App) -> gpui::Div {
    widgets::card(cx)
        .flex_none()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .child(widgets::section_label(label, cx))
}
