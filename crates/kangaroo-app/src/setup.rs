//! The setup form: one set of fields, drawn two ways.
//!
//! On first run the fields are a full-window wizard, one step at a time. After
//! that the same fields are a single scrolling page under Profile in the
//! navigation column. Both write the same `Profile`, so there is one model of
//! what a user can say about their search.

use crate::AppView;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Entity, KeyDownEvent, SharedString, Window, div};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::combobox::{Combobox, ComboboxState};
use gpui_component::input::{Input, InputState, TextareaState};
use gpui_component::radio::{Radio, RadioGroup};
use gpui_component::searchable_list::{SearchableListItem, SearchableVec};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use kangaroo_protocol::{
    Candidate, CompFloor, Eligibility, Exclusions, Onboarding, Place, Places, Profile, Remote,
    Targets, cities_catalog, places_catalog, roles_catalog,
};

/// The keys that activate a custom control drawn as a button. GPUI's `Button`
/// owns Enter and Space; a labelled `div` has to do it itself.
fn activation_key(event: &KeyDownEvent) -> bool {
    !event.is_held && matches!(event.keystroke.key.as_str(), "enter" | "space")
}

fn title_case(text: &str) -> String {
    text.split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn city_key(city: cities_catalog::City) -> String {
    format!("{}|{}|{}", city.name, city.country, city.region_code)
}

/// "Vancouver, British Columbia, Canada" — one gazetteer row, not a metro alias.
fn city_label(city: cities_catalog::City) -> String {
    let name = title_case(city.name);
    let region = cities_catalog::region_name(city.country, city.region_code)
        .map(title_case)
        .unwrap_or_default();
    let country = if city.country == "CA" {
        "Canada"
    } else {
        "United States"
    };
    if region.is_empty() {
        format!("{name}, {country}")
    } else {
        format!("{name}, {region}, {country}")
    }
}

#[derive(Clone)]
pub struct CityChoice {
    key: String,
    title: SharedString,
}

impl CityChoice {
    fn new(city: cities_catalog::City) -> Self {
        Self {
            key: city_key(city),
            title: city_label(city).into(),
        }
    }
}

impl SearchableListItem for CityChoice {
    type Value = String;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &String {
        &self.key
    }
}

/// What a selectable card does when pressed. One action type serves the Roles
/// and Places steps so both draw the same card.
#[derive(Clone, Copy)]
pub enum ChoiceAction {
    Kind(&'static str),
    Area(&'static str),
    Level(&'static str),
    Arrangement(&'static str),
    Remote(&'static str),
    Relocate(bool),
    Auth(&'static str),
    Sponsor(&'static str),
    Tn,
}

/// One selectable card, shared by Roles and Places. The blurb is read aloud,
/// not drawn, so no step gains small print under its label.
fn choice_card(
    id: String,
    label: String,
    blurb: &'static str,
    selected: bool,
    action: ChoiceAction,
    cx: &mut Context<AppView>,
) -> AnyElement {
    let (primary, border, muted) = (
        cx.theme().primary,
        cx.theme().border,
        cx.theme().muted_foreground,
    );
    div()
        .id(id)
        .w(crate::tokens::layout::kind_card())
        .h(crate::tokens::layout::kind_card_height())
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .border_1()
        .border_color(if selected { primary } else { border })
        .bg(if selected {
            primary.opacity(0.08)
        } else {
            cx.theme().secondary.opacity(0.04)
        })
        .px_2()
        .text_size(crate::tokens::type_size::body())
        .text_color(if selected { primary } else { muted })
        .role(gpui::Role::Button)
        .aria_label(if blurb.is_empty() {
            label.clone()
        } else {
            format!("{label}. {blurb}")
        })
        .aria_selected(selected)
        .tab_index(0)
        .cursor_pointer()
        .focus(|style| style.border_color(primary))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.form.apply(action);
            cx.notify();
        }))
        .on_key_down(cx.listener(move |this, event, _, cx| {
            if activation_key(event) {
                this.form.apply(action);
                cx.notify();
            }
        }))
        .child(label)
        .into_any_element()
}

/// The five steps of setup, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupStep {
    You,
    Roles,
    Places,
    Pay,
    Review,
}

impl SetupStep {
    pub const ALL: [SetupStep; 5] = [
        SetupStep::You,
        SetupStep::Roles,
        SetupStep::Places,
        SetupStep::Pay,
        SetupStep::Review,
    ];

    pub fn title(self) -> &'static str {
        match self {
            SetupStep::You => "About you",
            SetupStep::Roles => "Roles",
            SetupStep::Places => "Places",
            SetupStep::Pay => "Pay & eligibility",
            SetupStep::Review => "Review",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|step| *step == self).unwrap_or(0)
    }

    pub fn next(self) -> Option<Self> {
        Self::ALL.get(self.index() + 1).copied()
    }

    pub fn back(self) -> Option<Self> {
        self.index().checked_sub(1).map(|index| Self::ALL[index])
    }
}

/// A validation or write error, pinned to the field that caused it. Keeping
/// the field with the message lets the form draw it next to the control and
/// move focus there, instead of stranding a message in a distant footer.
#[derive(Clone, Debug)]
pub struct FieldError {
    pub field: &'static str,
    pub message: String,
}

/// The editable form. The text fields hold their own buffer; the choices are
/// plain values here. Saving reads both, so no input event has to be watched.
pub struct ProfileForm {
    pub name: Entity<InputState>,
    /// Extracted resume text. Hidden from the form; the file card below is the
    /// control the candidate sees.
    pub resume: Entity<TextareaState>,
    /// The file the text came from, kept so the card still names it after a
    /// reload.
    pub resume_name: Option<String>,
    /// Why the last file could not be used, if it could not.
    pub resume_error: Option<String>,
    /// True when the resume changed here, so the save writes even an empty
    /// buffer instead of silently keeping the file already on disk.
    pub resume_dirty: bool,
    pub personal_site: Entity<InputState>,
    pub linkedin: Entity<InputState>,
    pub title: Entity<InputState>,
    /// The searchable city picker; its single selected value is the current city.
    pub city_combo: Entity<ComboboxState<SearchableVec<CityChoice>>>,
    pub arrangements: Vec<String>,
    pub relocate: bool,
    pub home: Entity<InputState>,
    pub city: Entity<InputState>,
    pub city_country: String,
    pub comp: Entity<InputState>,
    pub comp_max: Entity<InputState>,
    pub max_age: Entity<InputState>,

    pub titles: Vec<String>,
    /// The Q1 kind key, or `"other"` when the candidate types titles instead.
    /// `None` until the first question is answered.
    pub kind: Option<String>,
    /// Keys into the role catalog, in the order the user ticked them.
    pub families: Vec<String>,
    pub entry: bool,
    pub mid: bool,
    pub senior: bool,
    pub internships: bool,

    /// The catalog metros, in the order the user ticked them.
    pub metros: Vec<String>,
    /// Cities the catalog does not list.
    pub custom: Vec<Place>,
    pub remote_canada: bool,
    pub remote_us: bool,
    pub catch_all: bool,

    pub currency: String,
    pub canada_authorized: bool,
    pub us_authorized: bool,
    pub canada_sponsorship: bool,
    pub us_sponsorship: bool,
    pub tn: bool,

    /// True once a stored profile has been copied into this form, so a later
    /// snapshot does not overwrite what the user is typing.
    pub loaded: bool,
    /// The error for the field that needs attention, or `None` when clear.
    pub error: Option<FieldError>,
    /// The form as it was when loaded or last saved. Compared with the live form
    /// to show whether Save has anything to write.
    pub saved_signature: Option<String>,
}

impl ProfileForm {
    pub fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let input = |placeholder: &str, window: &mut Window, cx: &mut Context<AppView>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder.to_owned()))
        };
        Self {
            name: input("Your name", window, cx),
            resume: cx.new(|cx| TextareaState::new(window, cx)),
            resume_name: None,
            resume_error: None,
            resume_dirty: false,
            personal_site: input("https://", window, cx),
            linkedin: input("https://linkedin.com/in/…", window, cx),
            title: input("e.g. research assistant", window, cx),
            city_combo: cx.new(|combo_cx| {
                let items: Vec<CityChoice> = cities_catalog::cities()
                    .iter()
                    .copied()
                    .map(CityChoice::new)
                    .collect();
                ComboboxState::new(SearchableVec::new(items), vec![], window, combo_cx)
                    .searchable(true)
            }),
            arrangements: Vec::new(),
            relocate: false,
            home: input("Vancouver, BC", window, cx),
            city: input("A city the list does not have", window, cx),
            city_country: "canada".into(),
            comp: input("0", window, cx),
            comp_max: input("0", window, cx),
            max_age: input("7", window, cx),
            titles: Vec::new(),
            kind: None,
            families: Vec::new(),
            entry: false,
            mid: false,
            senior: false,
            internships: false,
            metros: Vec::new(),
            custom: Vec::new(),
            remote_canada: true,
            remote_us: false,
            catch_all: false,
            currency: "CAD".into(),
            canada_authorized: true,
            us_authorized: false,
            canada_sponsorship: false,
            us_sponsorship: false,
            tn: true,
            loaded: false,
            error: None,
            saved_signature: None,
        }
    }

    /// Forget an error once the user has done something about it.
    pub fn clear_error(&mut self) {
        self.error = None;
    }

    /// Choose the Q1 kind. The Q2 areas belong to one kind, so changing the
    /// answer clears them; a second press on the same card is a no-op.
    pub fn select_kind(&mut self, key: &str) {
        if self.kind.as_deref() == Some(key) {
            return;
        }
        self.kind = Some(key.to_owned());
        self.families.clear();
        self.error = None;
    }

    /// Toggle a Q2 area. The cards are independent, so any number can be held.
    pub fn toggle_area(&mut self, key: &str) {
        match self.families.iter().position(|item| item == key) {
            Some(index) => {
                self.families.remove(index);
            }
            None => self.families.push(key.to_owned()),
        }
        self.error = None;
    }

    /// Toggle one level card. Levels are independent, not a ranked single choice.
    pub fn toggle_level(&mut self, key: &str) {
        match key {
            "entry" => self.entry = !self.entry,
            "mid" => self.mid = !self.mid,
            "senior" => self.senior = !self.senior,
            "internships" => self.internships = !self.internships,
            _ => {}
        }
        self.error = None;
    }

    pub fn toggle_arrangement(&mut self, key: &str) {
        match self.arrangements.iter().position(|item| item == key) {
            Some(index) => {
                self.arrangements.remove(index);
            }
            None => self.arrangements.push(key.to_owned()),
        }
        self.error = None;
    }

    pub fn set_remote(&mut self, key: &str) {
        match key {
            "canada" => self.remote_canada = !self.remote_canada,
            "us" => self.remote_us = !self.remote_us,
            _ => {}
        }
        self.error = None;
    }

    /// Dispatch from a shared card. Roles and Places both use it.
    pub fn apply(&mut self, action: ChoiceAction) {
        match action {
            ChoiceAction::Kind(key) => self.select_kind(key),
            ChoiceAction::Area(key) => self.toggle_area(key),
            ChoiceAction::Level(key) => self.toggle_level(key),
            ChoiceAction::Arrangement(key) => self.toggle_arrangement(key),
            ChoiceAction::Remote(key) => self.set_remote(key),
            ChoiceAction::Relocate(value) => {
                self.relocate = value;
                self.error = None;
            }
            ChoiceAction::Auth(key) => {
                match key {
                    "canada" => self.canada_authorized = !self.canada_authorized,
                    _ => self.us_authorized = !self.us_authorized,
                }
                self.error = None;
            }
            ChoiceAction::Sponsor(key) => {
                match key {
                    "canada" => self.canada_sponsorship = !self.canada_sponsorship,
                    _ => self.us_sponsorship = !self.us_sponsorship,
                }
                self.error = None;
            }
            ChoiceAction::Tn => {
                self.tn = !self.tn;
                self.error = None;
            }
        }
    }

    /// Pin a message to the field that needs attention.
    pub fn set_error(&mut self, field: &'static str, message: impl Into<String>) {
        self.error = Some(FieldError {
            field,
            message: message.into(),
        });
    }

    /// Whether the form differs from what was loaded or last saved.
    pub fn dirty(&self, cx: &gpui::App) -> bool {
        let Some(saved) = &self.saved_signature else {
            return false;
        };
        match serde_json::to_string(&self.to_profile(cx)) {
            Ok(current) => current != *saved || self.resume_dirty,
            Err(_) => self.resume_dirty,
        }
    }

    /// Mark the current values as the saved baseline.
    pub fn mark_saved(&mut self, cx: &gpui::App) {
        self.saved_signature = serde_json::to_string(&self.to_profile(cx)).ok();
        self.resume_dirty = false;
        self.error = None;
    }

    /// Copy a stored profile into the form. Runs once per profile, so a user
    /// who is halfway through editing is never reset by a snapshot.
    pub fn load(&mut self, profile: &Profile, window: &mut Window, cx: &mut Context<AppView>) {
        self.name.update(cx, |state, cx| {
            state.set_value(profile.candidate.name.clone(), window, cx)
        });
        self.resume_name = profile.candidate.resume_name.clone();
        self.resume_error = None;
        self.resume_dirty = false;
        self.personal_site.update(cx, |state, cx| {
            state.set_value(
                profile.candidate.personal_site.clone().unwrap_or_default(),
                window,
                cx,
            )
        });
        self.linkedin.update(cx, |state, cx| {
            state.set_value(
                profile.candidate.linkedin.clone().unwrap_or_default(),
                window,
                cx,
            )
        });
        self.home.update(cx, |state, cx| {
            state.set_value(profile.places.home.clone(), window, cx)
        });
        self.comp.update(cx, |state, cx| {
            state.set_value(profile.comp.amount.to_string(), window, cx)
        });
        self.comp_max.update(cx, |state, cx| {
            state.set_value(profile.comp.max_amount.to_string(), window, cx)
        });
        self.max_age.update(cx, |state, cx| {
            state.set_value(profile.targets.max_age_days.to_string(), window, cx)
        });

        self.titles = profile.targets.titles.clone();
        self.families = profile.targets.families.clone();
        // The saved profile stores areas, not the card that led to them. The
        // first area stands for the kind; typed titles alone mean "other".
        self.kind = self
            .families
            .first()
            .and_then(|key| roles_catalog::family(key))
            .map(|family| family.kind.to_owned())
            .or_else(|| (!profile.targets.titles.is_empty()).then(|| "other".to_owned()));
        self.entry = profile.targets.entry;
        self.mid = profile.targets.mid;
        self.senior = profile.targets.senior;
        self.internships = profile.targets.internships;

        let saved_city = profile.places.current_city.clone().or_else(|| {
            profile
                .places
                .metros
                .first()
                .filter(|place| places_catalog::metro(&place.key).is_some())
                .map(|place| place.key.clone())
        });
        if let Some(key) = &saved_city {
            self.city_combo.update(cx, |combo, combo_cx| {
                combo.set_selected_values(std::slice::from_ref(key), window, combo_cx);
            });
        }
        self.arrangements = profile.places.arrangements.clone();
        self.relocate =
            profile.places.relocate || profile.eligibility.willing_to_relocate.unwrap_or(false);
        self.metros.clear();
        self.custom.clear();
        for place in &profile.places.metros {
            if places_catalog::metro(&place.key).is_some() {
                self.metros.push(place.key.clone());
            } else {
                self.custom.push(place.clone());
            }
        }
        self.remote_canada = profile.places.remote.canada;
        self.remote_us = profile.places.remote.us;
        self.catch_all = profile.places.catch_all.is_some();
        self.currency = profile.comp.currency.clone();
        self.canada_authorized = profile.eligibility.canada_authorized;
        self.us_authorized = profile.eligibility.us_authorized;
        self.canada_sponsorship = profile.eligibility.canada_needs_sponsorship;
        self.us_sponsorship = profile.eligibility.us_needs_sponsorship;
        self.tn = profile.eligibility.tn_eligible;
        self.loaded = true;
        // The signature is taken from the form, not the stored profile, so it
        // normalises the same way `to_profile` does on every later comparison.
        self.mark_saved(&*cx);
    }

    /// Fill the hidden resume buffer from the text the server loaded.
    pub fn set_resume(&mut self, text: String, window: &mut Window, cx: &mut Context<AppView>) {
        self.resume.update(cx, |state, cx| {
            state.set_value(text, window, cx);
        });
    }

    /// Take the text from a file the candidate just picked. This is a change
    /// even when the text matches what was there, so the write reaches disk.
    pub fn set_picked_resume(
        &mut self,
        name: String,
        text: String,
        window: &mut Window,
        cx: &mut Context<AppView>,
    ) {
        self.resume_name = Some(name);
        self.resume_error = None;
        self.resume_dirty = true;
        self.set_resume(text, window, cx);
    }

    /// Forget the file and clear its text on the next save.
    pub fn clear_resume(&mut self, window: &mut Window, cx: &mut Context<AppView>) {
        self.resume_name = None;
        self.resume_error = None;
        self.resume_dirty = true;
        self.set_resume(String::new(), window, cx);
    }

    pub fn resume_text(&self, cx: &gpui::App) -> String {
        self.resume.read(cx).value().to_string()
    }

    /// The profile the form describes. Parsing is lenient here; a step's error
    /// catches a value that does not parse before this is called.
    pub fn to_profile(&self, cx: &gpui::App) -> Profile {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_string();
        let places = {
            // The chosen gazetteer row is the one place the scan filters
            // around. It is a city, never a metro alias like "Greater Vancouver".
            let chosen = self
                .city_combo
                .read(cx)
                .selected_value()
                .and_then(|key| {
                    cities_catalog::cities()
                        .iter()
                        .copied()
                        .find(|city| city_key(*city) == key)
                })
                .map(|city| {
                    let region = cities_catalog::region_name(city.country, city.region_code)
                        .map(title_case)
                        .unwrap_or_else(|| city.country.to_owned());
                    Place {
                        key: city_key(city),
                        label: city_label(city),
                        country: if city.country == "CA" {
                            "canada"
                        } else {
                            "usa"
                        }
                        .into(),
                        search_location: Some(format!("{}, {}", title_case(city.name), region)),
                        cities: vec![city.name.to_owned()],
                        ambiguous_cities: Vec::new(),
                    }
                });
            let home = chosen
                .as_ref()
                .and_then(|place| place.search_location.clone())
                .unwrap_or_else(|| text(&self.home));
            Places {
                home,
                current_city: chosen.as_ref().map(|place| place.key.clone()),
                arrangements: self.arrangements.clone(),
                relocate: self.relocate,
                metros: chosen.into_iter().collect(),
                catch_all: self.catch_all.then(|| Place {
                    key: "rest_of_canada".into(),
                    label: "Rest of Canada".into(),
                    country: "canada".into(),
                    ..Place::default()
                }),
                remote: Remote {
                    enabled: self.remote_canada || self.remote_us,
                    canada: self.remote_canada,
                    us: self.remote_us,
                    ..Remote::default()
                },
            }
        };
        Profile {
            version: 1,
            onboarding: Onboarding { completed_at: None },
            candidate: Candidate {
                name: text(&self.name),
                resume_path: format!(
                    "{}/{}",
                    kangaroo_protocol::PROFILE_DIR,
                    kangaroo_protocol::RESUME_FILE
                ),
                resume_name: self.resume_name.clone(),
                personal_site: non_empty(&text(&self.personal_site)),
                linkedin: non_empty(&text(&self.linkedin)),
                skills: Vec::new(),
            },
            targets: Targets {
                titles: {
                    let mut titles = self.titles.clone();
                    // A typed title counts even if the Add button was not pressed.
                    let pending = text(&self.title);
                    if !pending.is_empty() && !titles.contains(&pending) {
                        titles.push(pending);
                    }
                    titles
                },
                families: self.families.clone(),
                entry: self.entry,
                mid: self.mid,
                senior: self.senior,
                internships: self.internships,
                max_age_days: text(&self.max_age).parse().unwrap_or(7),
            },
            places,
            comp: CompFloor {
                amount: text(&self.comp).parse().unwrap_or(0),
                max_amount: text(&self.comp_max).parse().unwrap_or(0),
                currency: self.currency.clone(),
            },
            eligibility: Eligibility {
                canada_authorized: self.canada_authorized,
                us_authorized: self.us_authorized,
                canada_needs_sponsorship: self.canada_sponsorship,
                us_needs_sponsorship: self.us_sponsorship,
                willing_to_relocate: Some(self.relocate),
                tn_eligible: self.tn,
            },
            exclude: Exclusions::default(),
        }
    }

    /// What this step still needs, with the field to attach it to, or `None`
    /// when the step can go forward.
    pub fn check(&self, step: SetupStep, cx: &gpui::App) -> Option<(&'static str, String)> {
        match step {
            SetupStep::You => self.name.read(cx).value().trim().is_empty().then(|| {
                (
                    "Name",
                    "Add your name, so the brief knows whose resume it reads.".to_owned(),
                )
            }),
            SetupStep::Roles => {
                let pending = self.title.read(cx).value().trim().to_owned();
                let Some(kind) = self.kind.as_deref() else {
                    return Some((
                        "Kind of work",
                        "Choose the kind of work you want.".to_owned(),
                    ));
                };
                if kind == "other" {
                    if self.titles.is_empty() && pending.is_empty() {
                        return Some((
                            "Exact job titles",
                            "Type at least one job title.".to_owned(),
                        ));
                    }
                } else if self.families.is_empty() && self.titles.is_empty() && pending.is_empty() {
                    return Some((
                        "Areas",
                        "Choose at least one area, or type an exact title.".to_owned(),
                    ));
                }
                let age = self.max_age.read(cx).value().trim().to_owned();
                if age.is_empty() {
                    return None;
                }
                match age.parse::<i64>() {
                    Ok(days) if (1..=90).contains(&days) => None,
                    _ => Some((
                        "Ignore postings older than",
                        "Use a whole number of days from 1 to 90.".to_owned(),
                    )),
                }
            }
            SetupStep::Places => {
                if self.city_combo.read(cx).selected_value().is_none() && !self.relocate {
                    return Some((
                        "Current city",
                        "Choose the city you live in, or say you will relocate.".to_owned(),
                    ));
                }
                if self.arrangements.is_empty() {
                    return Some((
                        "How you want to work",
                        "Choose at least one of remote, hybrid or in person.".to_owned(),
                    ));
                }
                None
            }
            SetupStep::Pay => {
                let minimum = self.comp.read(cx).value();
                let minimum = minimum.trim();
                if minimum.is_empty() {
                    return None;
                }
                let min = match minimum.parse::<i64>() {
                    Ok(value) if value >= 0 => value,
                    _ => {
                        return Some((
                            "Salary range",
                            "Use a whole number, zero or more.".to_owned(),
                        ));
                    }
                };
                let ceiling = self.comp_max.read(cx).value();
                let ceiling = ceiling.trim();
                if ceiling.is_empty() {
                    return None;
                }
                match ceiling.parse::<i64>() {
                    Ok(value) if value == 0 || value >= min => None,
                    _ => Some((
                        "Salary range",
                        "The top must be zero or at least the minimum.".to_owned(),
                    )),
                }
            }
            SetupStep::Review => SetupStep::ALL
                .iter()
                .copied()
                .filter(|step| *step != SetupStep::Review)
                .find_map(|step| self.check(step, cx)),
        }
    }

    /// The first step with an unresolved field, used when a write fails for a
    /// reason the form itself cannot see.
    pub fn first_invalid(&self, cx: &gpui::App) -> SetupStep {
        SetupStep::ALL
            .iter()
            .copied()
            .find(|step| self.check(*step, cx).is_some())
            .unwrap_or(SetupStep::You)
    }

    /// The review step: the choices as sentences, not as controls.
    pub fn summary(&self, cx: &gpui::App) -> Vec<(&'static str, String)> {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_string();
        let mut roles = if self.families.is_empty() {
            "none".to_owned()
        } else {
            self.families
                .iter()
                .map(|key| {
                    roles_catalog::family(key)
                        .map(|family| family.label.to_owned())
                        .unwrap_or_else(|| key.clone())
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let pending = text(&self.title);
        if !pending.is_empty() && !self.titles.contains(&pending) && !roles.contains(&pending) {
            roles = if roles == "none" {
                pending
            } else {
                format!("{roles}, {pending}")
            };
        }
        let roles = if self.titles.is_empty() {
            roles
        } else {
            format!("{roles} — also {}", self.titles.join(", "))
        };
        let kind = self
            .kind
            .as_deref()
            .and_then(|key| roles_catalog::kind(key))
            .map(|item| item.label.to_owned())
            .unwrap_or_else(|| "Other".to_owned());
        let roles = format!("{kind}: {roles}");
        let levels = [
            self.entry.then_some("entry level"),
            self.mid.then_some("mid level"),
            self.senior.then_some("senior"),
            self.internships.then_some("internships"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        let levels = if levels.is_empty() {
            "no level chosen".to_owned()
        } else {
            levels.join(", ")
        };
        let mut places: Vec<String> = Vec::new();
        if let Some(key) = self.city_combo.read(cx).selected_value() {
            places.push(
                cities_catalog::cities()
                    .iter()
                    .find(|city| city_key(**city) == key)
                    .map(|city| city_label(*city))
                    .unwrap_or(key),
            );
        } else {
            places.push("no current city".to_owned());
        }
        let arrangements = if self.arrangements.is_empty() {
            "none".to_owned()
        } else {
            self.arrangements.join(", ")
        };
        places.push(arrangements);
        if self.remote_canada {
            places.push("remote (Canada)".into());
        }
        if self.remote_us {
            places.push("remote (US or anywhere)".into());
        }
        places.push(if self.relocate {
            "willing to relocate".to_owned()
        } else {
            "not relocating".to_owned()
        });
        let places = places.join(" · ");
        let minimum = text(&self.comp);
        let ceiling = text(&self.comp_max);
        let comp = if minimum.is_empty() || minimum == "0" {
            "no floor".to_owned()
        } else if ceiling.is_empty() || ceiling == "0" {
            format!("{} {} or more", minimum, self.currency)
        } else {
            format!("{}–{} {}", minimum, ceiling, self.currency)
        };
        let eligibility = [
            self.canada_authorized.then_some("authorized in Canada"),
            self.us_authorized.then_some("authorized in the US"),
            self.canada_sponsorship.then_some("sponsorship in Canada"),
            self.us_sponsorship.then_some("sponsorship in the US"),
            self.tn.then_some("TN eligible"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
        vec![
            ("Name", text(&self.name)),
            (
                "Personal site",
                non_empty(&text(&self.personal_site)).unwrap_or_else(|| "none".to_owned()),
            ),
            (
                "LinkedIn",
                non_empty(&text(&self.linkedin)).unwrap_or_else(|| "none".to_owned()),
            ),
            ("Roles", roles),
            ("Levels", levels),
            ("Places", places),
            (
                "Job board city",
                if text(&self.home).is_empty() {
                    "from the first place".to_owned()
                } else {
                    text(&self.home)
                },
            ),
            ("Salary range", comp),
            ("Eligibility", eligibility),
            (
                "Postings newer than",
                format!("{} days", text(&self.max_age).parse::<i64>().unwrap_or(7)),
            ),
            (
                "Resume",
                if self.resume_text(cx).trim().is_empty() {
                    "no file chosen".to_owned()
                } else {
                    match &self.resume_name {
                        Some(name) => format!("{name} — {} characters", self.resume_text(cx).len()),
                        None => format!("on file — {} characters", self.resume_text(cx).len()),
                    }
                },
            ),
        ]
    }

    /// A labelled control. Only the field's own error is drawn beneath it, so
    /// no small print separates one question from the next.
    fn field(&self, label: &'static str, control: AnyElement, cx: &gpui::App) -> AnyElement {
        let error = self
            .error
            .as_ref()
            .filter(|error| error.field == label)
            .map(|error| error.message.clone());
        render_field(label, control, error, cx)
    }

    /// One step's fields, without the step's heading or the footer.
    pub fn render_step(&self, step: SetupStep, cx: &mut Context<AppView>) -> AnyElement {
        match step {
            SetupStep::You => self.render_you(cx),
            SetupStep::Roles => self.render_roles(cx),
            SetupStep::Places => self.render_places(cx),
            SetupStep::Pay => self.render_pay(cx),
            SetupStep::Review => self.render_review(cx),
        }
    }

    fn render_you(&self, cx: &mut Context<AppView>) -> AnyElement {
        let error = self.resume_error.clone();
        let failure = |message: String| {
            div()
                .id("resume-file-error")
                .role(gpui::Role::Alert)
                .aria_label("Resume file error")
                .text_size(crate::tokens::type_size::caption())
                .text_color(cx.theme().danger)
                .whitespace_normal()
                .child(message)
        };
        // The brief engine reads text, not documents. A picked file is shown by
        // name here while its extracted text sits in the hidden buffer below.
        let resume_control = if let Some(name) = &self.resume_name {
            v_flex()
                .gap_2()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .text_size(crate::tokens::type_size::body())
                                .child(name.clone()),
                        )
                        .child(
                            Button::new("resume-replace")
                                .outline()
                                .small()
                                .label("Replace")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.choose_resume(window, cx);
                                })),
                        )
                        .child(
                            Button::new("resume-remove")
                                .outline()
                                .small()
                                .label("Remove")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_resume(window, cx);
                                })),
                        ),
                )
                .when_some(error, |el, error| el.child(failure(error)))
                .into_any_element()
        } else {
            v_flex()
                .gap_2()
                .child(
                    Button::new("resume-choose")
                        .primary()
                        .small()
                        .label("Choose a PDF or DOCX")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.choose_resume(window, cx);
                        })),
                )
                .when_some(error, |el, error| el.child(failure(error)))
                .into_any_element()
        };
        v_flex()
            .gap_4()
            .child(
                self.field(
                    "Name",
                    Input::new(&self.name)
                        .w(crate::tokens::layout::field_input())
                        .into_any_element(),
                    &*cx,
                ),
            )
            .child(
                self.field(
                    "Personal site",
                    Input::new(&self.personal_site)
                        .w(crate::tokens::layout::field_input())
                        .into_any_element(),
                    &*cx,
                ),
            )
            .child(
                self.field(
                    "LinkedIn",
                    Input::new(&self.linkedin)
                        .w(crate::tokens::layout::field_input())
                        .into_any_element(),
                    &*cx,
                ),
            )
            .child(self.field("Resume", resume_control, &*cx))
            .into_any_element()
    }

    fn render_roles(&self, cx: &mut Context<AppView>) -> AnyElement {
        let title_row = h_flex()
            .gap_2()
            .items_end()
            .child(div().flex_1().child(Input::new(&self.title).w_full()))
            .child(
                Button::new("add-title")
                    .small()
                    .icon(Icon::new(IconName::Plus).with_size(crate::tokens::icon(cx, 13.)))
                    .label("Add")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.add_title(window, cx);
                    })),
            );
        let chips = h_flex().flex_wrap().gap_1p5().children(
            self.titles
                .iter()
                .enumerate()
                .map(|(index, title)| {
                    let title = title.clone();
                    h_flex()
                        .items_center()
                        .gap_1()
                        .pl_2()
                        .pr_1()
                        .py_0p5()
                        .rounded_full()
                        .bg(cx.theme().secondary.opacity(0.08))
                        .child(
                            div()
                                .text_size(crate::tokens::type_size::caption())
                                .child(title.clone()),
                        )
                        .child(
                            div()
                                .id(("rm-title", index))
                                .role(gpui::Role::Button)
                                .aria_label(format!("Remove title {title}"))
                                .tab_index(0)
                                .cursor_pointer()
                                .text_color(cx.theme().muted_foreground)
                                .hover(|style| style.text_color(cx.theme().danger))
                                .focus(|style| style.text_color(cx.theme().danger))
                                .on_click({
                                    let title = title.clone();
                                    cx.listener(move |this, _, _, cx| {
                                        this.remove_title(&title, cx);
                                    })
                                })
                                .on_key_down({
                                    let title = title.clone();
                                    cx.listener(move |this, event, _, cx| {
                                        if activation_key(event) {
                                            this.remove_title(&title, cx);
                                        }
                                    })
                                })
                                .child(
                                    Icon::new(IconName::Close)
                                        .with_size(crate::tokens::icon(cx, 11.)),
                                ),
                        )
                        .into_any_element()
                })
                .collect::<Vec<_>>(),
        );
        // Q1: one broad kind, "Other" as the last card.
        let mut kind_cards: Vec<AnyElement> = roles_catalog::kinds()
            .iter()
            .map(|item| {
                choice_card(
                    format!("role-kind-{}", item.key),
                    item.label.to_owned(),
                    item.blurb,
                    self.kind.as_deref() == Some(item.key),
                    ChoiceAction::Kind(item.key),
                    cx,
                )
            })
            .collect();
        kind_cards.push(choice_card(
            "role-kind-other".to_owned(),
            "Other — I'll type titles".to_owned(),
            "None of these fit; enter exact job titles.",
            self.kind.as_deref() == Some("other"),
            ChoiceAction::Kind("other"),
            cx,
        ));
        let kinds_grid = h_flex().flex_wrap().gap_2().children(kind_cards);
        // Q2: every area of the chosen kind, on the same cards, any number held.
        // Nothing is shown until Q1 is answered; "Other" skips to typed titles.
        let areas = self
            .kind
            .as_deref()
            .filter(|key| *key != "other")
            .map(|key| {
                let cards: Vec<AnyElement> = roles_catalog::in_kind(key)
                    .map(|area| {
                        choice_card(
                            format!("role-area-{}", area.key),
                            area.label.to_owned(),
                            "",
                            self.families.iter().any(|key| key == area.key),
                            ChoiceAction::Area(area.key),
                            cx,
                        )
                    })
                    .collect();
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .children(cards)
                    .into_any_element()
            });
        let level_cards: Vec<AnyElement> = [
            ("entry", "Entry level", self.entry),
            ("mid", "Mid level", self.mid),
            ("senior", "Senior", self.senior),
            ("internships", "Internships / co-op", self.internships),
        ]
        .into_iter()
        .map(|(key, label, selected)| {
            choice_card(
                format!("role-level-{key}"),
                label.to_owned(),
                "",
                selected,
                ChoiceAction::Level(key),
                cx,
            )
        })
        .collect();
        let levels_grid = h_flex().flex_wrap().gap_2().children(level_cards);
        let mut body =
            v_flex()
                .gap_4()
                .child(self.field("Kind of work", kinds_grid.into_any_element(), &*cx));
        if let Some(areas) = areas {
            body = body.child(self.field("Areas", areas, &*cx));
        }
        if self.kind.is_some() {
            body = body
                .child(self.field("Exact job titles", title_row.into_any_element(), &*cx))
                .when(!self.titles.is_empty(), |el| el.child(chips));
        }
        body = body
            .child(self.field("Levels", levels_grid.into_any_element(), &*cx))
            .child(
                self.field(
                    "Ignore postings older than",
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .w(crate::tokens::layout::short_input())
                                .child(Input::new(&self.max_age).w_full()),
                        )
                        .child(
                            div()
                                .text_size(crate::tokens::type_size::body())
                                .text_color(cx.theme().muted_foreground)
                                .child("days"),
                        )
                        .into_any_element(),
                    cx,
                ),
            );
        body.into_any_element()
    }

    fn render_places(&self, cx: &mut Context<AppView>) -> AnyElement {
        // Q1: type a city and match it to a row in cities15000. The picker's
        // selected value is one real city, never a metro alias.
        let city_picker = Combobox::new(&self.city_combo)
            .placeholder("Search a city")
            .search_placeholder("Type a city name")
            .menu_width(crate::tokens::layout::field_input())
            .menu_max_h(crate::tokens::pixels(cx, 240.))
            .cleanable(true)
            .into_any_element();

        // Q2: how the candidate wants to work. Any number of these can hold.
        let arrangement_cards: Vec<AnyElement> = [
            ("remote", "Remote"),
            ("hybrid", "Hybrid"),
            ("in_person", "In person"),
        ]
        .into_iter()
        .map(|(key, label)| {
            choice_card(
                format!("place-arrangement-{key}"),
                label.to_owned(),
                "",
                self.arrangements.iter().any(|item| item == key),
                ChoiceAction::Arrangement(key),
                cx,
            )
        })
        .collect();
        let arrangements_grid = h_flex().flex_wrap().gap_2().children(arrangement_cards);

        // Q3: remote still splits Canada-eligible from US-only, because work
        // authorization depends on it. It only matters when Remote is chosen.
        let remote_cards: Vec<AnyElement> = [("canada", "Canada or anywhere"), ("us", "US-only")]
            .into_iter()
            .map(|(key, label)| {
                choice_card(
                    format!("place-remote-{key}"),
                    label.to_owned(),
                    "",
                    match key {
                        "canada" => self.remote_canada,
                        _ => self.remote_us,
                    },
                    ChoiceAction::Remote(key),
                    cx,
                )
            })
            .collect();
        let remote_grid = h_flex().flex_wrap().gap_2().children(remote_cards);

        // Q4: relocation moved here from Pay. Saying yes means location stops
        // being a filter; no keeps the search around the current city.
        let relocate_cards: Vec<AnyElement> = [
            (false, "Stay near this city"),
            (true, "Willing to relocate"),
        ]
        .into_iter()
        .map(|(value, label)| {
            choice_card(
                format!("place-relocate-{value}"),
                label.to_owned(),
                "",
                self.relocate == value,
                ChoiceAction::Relocate(value),
                cx,
            )
        })
        .collect();
        let relocate_grid = h_flex().flex_wrap().gap_2().children(relocate_cards);

        let mut body = v_flex()
            .gap_4()
            .child(self.field("Current city", city_picker, &*cx))
            .child(self.field(
                "How you want to work",
                arrangements_grid.into_any_element(),
                &*cx,
            ));
        if self.arrangements.iter().any(|key| key == "remote") {
            body = body.child(self.field("Remote locations", remote_grid.into_any_element(), &*cx));
        }
        body = body.child(self.field("Relocation", relocate_grid.into_any_element(), &*cx));
        body.into_any_element()
    }

    fn render_pay(&self, cx: &mut Context<AppView>) -> AnyElement {
        let currency = RadioGroup::horizontal("currency")
            .selected_index(Some(if self.currency == "USD" { 1 } else { 0 }))
            .child(Radio::new("currency-cad").label("CAD"))
            .child(Radio::new("currency-usd").label("USD"))
            .on_change(cx.listener(|this, index, _, cx| {
                this.form.currency = if *index == 1 { "USD" } else { "CAD" }.into();
                cx.notify();
            }));
        let salary = h_flex()
            .gap_2()
            .items_center()
            .child(
                div()
                    .w(crate::tokens::layout::amount_input())
                    .child(Input::new(&self.comp).w_full()),
            )
            .child(
                div()
                    .text_size(crate::tokens::type_size::body())
                    .text_color(cx.theme().muted_foreground)
                    .child("to"),
            )
            .child(
                div()
                    .w(crate::tokens::layout::amount_input())
                    .child(Input::new(&self.comp_max).w_full()),
            )
            .child(currency);

        let auth_cards: Vec<AnyElement> = [("canada", "Canada"), ("us", "United States")]
            .into_iter()
            .map(|(key, label)| {
                choice_card(
                    format!("elig-auth-{key}"),
                    label.to_owned(),
                    "",
                    match key {
                        "canada" => self.canada_authorized,
                        _ => self.us_authorized,
                    },
                    ChoiceAction::Auth(key),
                    cx,
                )
            })
            .collect();
        let auth_grid = h_flex().flex_wrap().gap_2().children(auth_cards);

        let sponsor_cards: Vec<AnyElement> = [("canada", "Canada"), ("us", "United States")]
            .into_iter()
            .map(|(key, label)| {
                choice_card(
                    format!("elig-sponsor-{key}"),
                    label.to_owned(),
                    "",
                    match key {
                        "canada" => self.canada_sponsorship,
                        _ => self.us_sponsorship,
                    },
                    ChoiceAction::Sponsor(key),
                    cx,
                )
            })
            .collect();
        let sponsor_grid = h_flex().flex_wrap().gap_2().children(sponsor_cards);

        let tn_card = choice_card(
            "elig-tn".to_owned(),
            "TN eligible".to_owned(),
            "",
            self.tn,
            ChoiceAction::Tn,
            cx,
        );

        v_flex()
            .gap_4()
            .child(self.field("Salary range", salary.into_any_element(), &*cx))
            .child(self.field("Authorized to work in", auth_grid.into_any_element(), &*cx))
            .child(self.field("Need sponsorship in", sponsor_grid.into_any_element(), &*cx))
            .child(self.field("US status", tn_card, &*cx))
            .into_any_element()
    }

    fn render_review(&self, cx: &mut Context<AppView>) -> AnyElement {
        v_flex()
            .gap_3()
            .children(self.summary(cx).into_iter().map(|(label, value)| {
                h_flex()
                    .items_start()
                    .gap_3()
                    .py_1()
                    .border_b_1()
                    .border_color(cx.theme().border.opacity(0.5))
                    .child(
                        div()
                            .w(crate::tokens::layout::summary_label())
                            .flex_shrink_0()
                            .text_size(crate::tokens::type_size::caption())
                            .text_color(cx.theme().muted_foreground)
                            .child(label),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(crate::tokens::type_size::body())
                            .whitespace_normal()
                            .child(value),
                    )
                    .into_any_element()
            }))
            .into_any_element()
    }
}

/// A labelled control, drawn from values only. The label sits above the
/// control; an error, when present, is announced as an alert directly beneath
/// it. This is the shape both the wizard and Profile use.
fn render_field(
    label: &str,
    control: AnyElement,
    error: Option<String>,
    cx: &gpui::App,
) -> AnyElement {
    v_flex()
        .gap_1()
        .id(format!("setup-field-{label}"))
        .role(gpui::Role::Group)
        .aria_label(label.to_owned())
        .aria_description(
            error
                .as_ref()
                .map(|e| format!("Error: {e}"))
                .unwrap_or_default(),
        )
        .child(
            div()
                .text_size(crate::tokens::type_size::caption())
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(label.to_owned()),
        )
        .child(control)
        .when_some(error, |el, message| {
            el.child(
                div()
                    .id(format!("setup-field-error-{label}"))
                    .role(gpui::Role::Alert)
                    .aria_label(format!("{label} error"))
                    .text_size(crate::tokens::type_size::caption())
                    .text_color(cx.theme().danger)
                    .whitespace_normal()
                    .child(message),
            )
        })
        .into_any_element()
}

/// A blank field is not an answer, so it stays out of the profile file.
fn non_empty(value: &str) -> Option<String> {
    (!value.trim().is_empty()).then(|| value.trim().to_owned())
}

/// The five progress segments in the stepper above the fields. A finished
/// segment is solid, the current one is a lighter wash, and the rest are the
/// hairline colour: position reads before any label does.
fn progress_segments(current: SetupStep, cx: &gpui::App) -> AnyElement {
    let (primary, border) = (cx.theme().primary, cx.theme().border);
    h_flex()
        .gap_1()
        .children(SetupStep::ALL.into_iter().map(|step| {
            div()
                .h(crate::tokens::layout::progress_bar())
                .flex_1()
                .rounded_full()
                .bg(if step.index() < current.index() {
                    primary
                } else if step == current {
                    primary.opacity(0.4)
                } else {
                    border
                })
                .into_any_element()
        }))
        .into_any_element()
}

/// The accessible name and state of a step in the top stepper.
fn step_label(step: SetupStep, current: SetupStep) -> String {
    let state = if step == current {
        "current step"
    } else if step.index() < current.index() {
        "completed"
    } else {
        "not started"
    };
    format!(
        "Step {} of {}: {}, {}",
        step.index() + 1,
        SetupStep::ALL.len(),
        step.title(),
        state
    )
}

/// The five steps as a stepper above the fields. The row of numbered segments
/// shows where the candidate is; the heading below names the current step, so
/// no label is repeated here.
pub fn render_step_progress(current: SetupStep, cx: &mut Context<AppView>) -> AnyElement {
    let (muted, primary) = (cx.theme().muted_foreground, cx.theme().primary);
    v_flex()
        .w_full()
        .gap_2()
        .child(
            div()
                .text_size(crate::tokens::type_size::caption())
                .text_color(muted)
                .child(format!(
                    "Step {} of {}",
                    current.index() + 1,
                    SetupStep::ALL.len()
                )),
        )
        .child(progress_segments(current, cx))
        .child(
            h_flex()
                .gap_2()
                .children(SetupStep::ALL.into_iter().map(|step| {
                    let active = step == current;
                    let done = step.index() < current.index();
                    div()
                        .id(("setup-step", step.index()))
                        .h(crate::tokens::layout::step_height())
                        .flex_1()
                        .rounded_md()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .text_size(crate::tokens::type_size::caption())
                        .font_weight(if active {
                            gpui::FontWeight::SEMIBOLD
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .aria_label(step_label(step, current))
                        .bg(if active {
                            primary.opacity(0.14)
                        } else if done {
                            primary.opacity(0.06)
                        } else {
                            muted.opacity(0.06)
                        })
                        .text_color(if active || done { primary } else { muted })
                        .when(step.index() <= current.index(), |el| {
                            el.role(gpui::Role::Button)
                                .tab_index(0)
                                .cursor_pointer()
                                .focus(|style| style.bg(primary.opacity(0.1)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.goto_step(step, current, cx);
                                }))
                                .on_key_down(cx.listener(move |this, event, _, cx| {
                                    if activation_key(event) {
                                        this.goto_step(step, current, cx);
                                    }
                                }))
                        })
                        .child(if done {
                            Icon::new(IconName::Check)
                                .with_size(crate::tokens::icon(cx, 11.))
                                .into_any_element()
                        } else {
                            div()
                                .child(format!("{}", step.index() + 1))
                                .into_any_element()
                        })
                        .into_any_element()
                })),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_walk_forward_and_back_in_order() {
        let steps = SetupStep::ALL;
        assert_eq!(steps.first().unwrap().back(), None);
        assert_eq!(steps.last().unwrap().next(), None);
        for (index, step) in steps.iter().enumerate() {
            assert_eq!(step.index(), index);
            assert_eq!(
                step.next().map(SetupStep::index),
                Some(index + 1).filter(|next| *next < steps.len())
            );
        }
    }
}
