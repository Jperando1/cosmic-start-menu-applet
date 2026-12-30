//! The Settings window: `cosmic-start-menu-applet --settings`, opened from
//! the app list or command line. Changes are saved as made; animation sliders
//! save when released. The menu re-reads the config each time it opens.

use cosmic::app::{Core, Task};
use cosmic::iced::{Alignment, Length, Subscription};
use cosmic::widget::{button, column, container, divider, radio, row, scrollable, text, toggler};
use cosmic::{Application, ApplicationExt, Element};
use std::path::PathBuf;

use crate::config::{Config, ListMode, MenuPosition, RightSide, Search, Slot, TileFinish, SLOTS};
use crate::fl;

const WINDOW_WIDTH: f32 = 440.0;
const WINDOW_HEIGHT: f32 = 640.0;

pub struct Settings {
    core: Core,
    config: Config,
    error: Option<String>,
    confirm_reset: bool,
    active_tab: SettingsTab,
    apps: Vec<crate::apps::App>,
    /// Installed candidates per default-app slot, in `SLOTS` order. Names
    /// for the dropdown (with "Automatic" first) and ids side by side.
    slot_names: Vec<Vec<String>>,
    slot_ids: Vec<Vec<String>>,
    icon_error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Tiles,
    Search,
    Apps,
}

/// The freedesktop category a slot's candidates carry.
fn slot_category(slot: Slot) -> &'static str {
    match slot {
        Slot::Browser => "WebBrowser",
        Slot::Files => "FileManager",
        Slot::Terminal => "TerminalEmulator",
        Slot::TaskManager => "Monitor",
    }
}

fn slot_label(slot: Slot) -> &'static str {
    match slot {
        Slot::Browser => "rail-browser",
        Slot::Files => "rail-files",
        Slot::Terminal => "rail-terminal",
        Slot::TaskManager => "rail-task-manager",
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    SelectTab(SettingsTab),
    SetFinish(TileFinish),
    SetMostUsed(bool),
    SetColumns(u8),
    SetPosition(MenuPosition),
    PreviewOpenAnimation(u16),
    PreviewCloseAnimation(u16),
    SaveAnimation,
    SetSearch(Search),
    SetIcon(String),
    BrowseIconFile,
    IconFileSelection(Result<Option<(String, PathBuf)>, String>),
    ValidateIconFile(String, Result<(), String>),
    SetLocked(bool),
    /// Pick a slot's app by dropdown index: 0 is "Automatic".
    SetDefaultApp(Slot, usize),
    ShowSlot(Slot, bool),
    ShowApp(String),
    SetTileNames(bool),
    SetTileColors(bool),
    SetListMode(ListMode),
    SetRightSide(RightSide),
    AskReset(bool),
    Reset,
    Present(Option<String>),
    Close,
}

impl Settings {
    /// Change one thing in the file as it is now, so edits the menu made
    /// while this window was open (pins, moves, modes) are kept.
    fn change(&mut self, f: impl FnOnce(&mut Config)) {
        match Config::update(f) {
            Ok(saved) => {
                self.config = saved;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }
}

impl Application for Settings {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "io.github.jjnuthuagen.StartMenuSettings";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: ()) -> (Self, Task<Message>) {
        let apps = crate::apps::load_all();
        let mut slot_names = Vec::with_capacity(SLOTS.len());
        let mut slot_ids = Vec::with_capacity(SLOTS.len());
        for slot in SLOTS {
            let category = slot_category(slot);
            let mut names = vec![fl!("default-auto")];
            let mut ids = Vec::new();
            for a in apps
                .iter()
                .filter(|a| a.categories.iter().any(|c| c == category))
            {
                names.push(a.name.clone());
                ids.push(a.id.clone());
            }
            slot_names.push(names);
            slot_ids.push(ids);
        }
        let mut settings = Self {
            core,
            config: Config::load(),
            error: None,
            confirm_reset: false,
            active_tab: SettingsTab::General,
            apps,
            slot_names,
            slot_ids,
            icon_error: None,
        };
        settings.set_header_title(fl!("settings-title"));
        let title = match settings.core.main_window_id() {
            Some(id) => settings.set_window_title(fl!("settings-title"), id),
            None => Task::none(),
        };
        (settings, title)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectTab(tab) => self.active_tab = tab,
            Message::SetFinish(finish) => {
                self.change(|c| c.finish = finish);
            }
            Message::SetColumns(n) => {
                self.change(|c| c.tile_columns = n);
            }
            Message::SetPosition(p) => {
                self.change(|c| c.menu_position = p);
            }
            Message::PreviewOpenAnimation(milliseconds) => {
                self.config.open_animation_ms = milliseconds;
            }
            Message::PreviewCloseAnimation(milliseconds) => {
                self.config.close_animation_ms = milliseconds;
            }
            Message::SaveAnimation => {
                let open = self
                    .config
                    .open_animation_ms
                    .min(crate::motion::MAX_ANIMATION_MS);
                let close = self
                    .config
                    .close_animation_ms
                    .min(crate::motion::MAX_ANIMATION_MS);
                self.change(|c| {
                    c.open_animation_ms = open;
                    c.close_animation_ms = close;
                });
            }
            Message::SetSearch(search) => {
                self.change(|c| c.search = search);
            }
            Message::SetIcon(name) => {
                self.icon_error = None;
                self.change(|c| c.panel_icon = name);
            }
            Message::BrowseIconFile => {
                let title = fl!("settings-icon-browse-title");
                let filter_label = fl!("settings-icon-image-files");
                return cosmic::task::future(async move {
                    use cosmic::dialog::file_chooser::{self, FileFilter};

                    let filter = FileFilter::new(&filter_label)
                        .glob("*.png")
                        .glob("*.jpg")
                        .glob("*.jpeg")
                        .glob("*.webp")
                        .glob("*.bmp")
                        .glob("*.gif");
                    let dialog = file_chooser::open::Dialog::new()
                        .title(title)
                        .filter(filter);
                    let selection = match dialog.open_file().await {
                        Ok(response) => {
                            let url = response.url().to_string();
                            response
                                .url()
                                .to_file_path()
                                .map(|path| Some((url, path)))
                                .map_err(|()| fl!("settings-icon-invalid-file-url"))
                        }
                        Err(file_chooser::Error::Cancelled) => Ok(None),
                        Err(error) => Err(error.to_string()),
                    };
                    Message::IconFileSelection(selection)
                });
            }
            Message::IconFileSelection(Ok(Some((url, path)))) => {
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            crate::panel_icon::decode(&path).map(|_| ())
                        })
                        .await
                        .map_err(|error| error.to_string())?
                    },
                    move |result| cosmic::action::app(Message::ValidateIconFile(url, result)),
                );
            }
            Message::IconFileSelection(Ok(None)) => {}
            Message::IconFileSelection(Err(error)) => self.icon_error = Some(error),
            Message::ValidateIconFile(url, Ok(())) => {
                self.icon_error = None;
                self.change(|c| c.panel_icon = url);
            }
            Message::ValidateIconFile(_, Err(error)) => self.icon_error = Some(error),
            Message::SetMostUsed(on) => {
                self.change(|c| c.show_most_used = on);
            }
            Message::SetLocked(on) => {
                self.change(|c| c.locked = on);
            }
            Message::SetDefaultApp(slot, index) => {
                let id = (index > 0)
                    .then(|| {
                        let n = SLOTS.iter().position(|&s| s == slot).unwrap_or(0);
                        self.slot_ids[n].get(index - 1).cloned()
                    })
                    .flatten();
                self.change(|c| c.system_panel.set_app(slot, id));
            }
            Message::ShowSlot(slot, on) => {
                self.change(|c| c.system_panel.set_shown(slot, on));
            }
            Message::ShowApp(id) => {
                self.change(|c| c.set_app_hidden(&id, false));
            }
            Message::SetTileNames(on) => {
                self.change(|c| c.show_tile_names = on);
            }
            Message::SetTileColors(on) => {
                self.change(|c| c.tile_colors_from_icon = on);
            }
            Message::SetListMode(mode) => {
                self.change(|c| c.list_mode = mode);
            }
            Message::SetRightSide(side) => {
                self.change(|c| c.right_side = side);
            }
            Message::AskReset(ask) => self.confirm_reset = ask,
            Message::Reset => {
                self.confirm_reset = false;
                let installed: Vec<String> =
                    crate::apps::load_all().into_iter().map(|a| a.id).collect();
                let favorites = crate::config::favorites_text();
                let groups = Config::seeded(&installed, favorites.as_deref()).groups;
                self.change(|c| c.groups = groups);
            }
            Message::Present(activation_token) => {
                // Raise the open window instead of opening a second one.
                if let Some(activation_token) = activation_token {
                    return cosmic::Task::done(cosmic::action::cosmic(
                        cosmic::app::Action::Activate(activation_token),
                    ));
                } else if let Some(id) = self.core.main_window_id() {
                    tracing::warn!("Settings present request did not include an activation token");
                    return cosmic::iced::window::gain_focus(id);
                }
            }
            Message::Close => return cosmic::iced::exit(),
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        // A later `--settings` invocation asking this window to come forward.
        Subscription::run_with((), |()| {
            futures::stream::unfold(crate::single_instance::requests(), |requests| async move {
                let mut receiver = requests?;
                receiver
                    .recv()
                    .await
                    .map(|token| (Message::Present(token), Some(receiver)))
            })
        })
    }

    fn view(&self) -> Element<'_, Message> {
        let space = self.core.system_theme().cosmic().spacing.space_s;

        let mut finish = column::with_capacity(4)
            .spacing(space / 2)
            .push(text::title4(fl!("settings-finish")));
        for (value, key) in [
            (TileFinish::Frosted, "finish-frosted"),
            (TileFinish::Solid, "finish-solid"),
            (TileFinish::Outline, "finish-outline"),
            (TileFinish::Accent, "finish-accent"),
        ] {
            finish = finish.push(radio(
                text::body(fl!(key)),
                value,
                Some(self.config.finish),
                Message::SetFinish,
            ));
        }

        let current = if self.config.tile_columns == 2 { 2 } else { 3 };
        let mut columns = column::with_capacity(3)
            .spacing(space / 2)
            .push(text::title4(fl!("settings-columns")));
        for (value, key) in [(3u8, "columns-three"), (2u8, "columns-two")] {
            columns = columns.push(radio(
                text::body(fl!(key)),
                value,
                Some(current),
                Message::SetColumns,
            ));
        }

        let mut position = column::with_capacity(5)
            .spacing(space / 2)
            .push(text::title4(fl!("settings-position")));
        for (value, key) in [
            (MenuPosition::Corner, "pos-corner"),
            (MenuPosition::Top, "pos-top"),
            (MenuPosition::Centre, "pos-centre"),
        ] {
            position = position.push(radio(
                text::body(fl!(key)),
                value,
                Some(self.config.menu_position),
                Message::SetPosition,
            ));
        }
        position = position.push(text::caption(fl!("settings-position-hint")));

        let open_ms = self
            .config
            .open_animation_ms
            .min(crate::motion::MAX_ANIMATION_MS);
        let close_ms = self
            .config
            .close_animation_ms
            .min(crate::motion::MAX_ANIMATION_MS);
        let animation = column::with_capacity(4)
            .spacing(space / 2)
            .push(text::title4(fl!("settings-animation")))
            .push(text::caption(fl!("settings-animation-hint")))
            .push(
                row::with_capacity(3)
                    .spacing(space / 2)
                    .align_y(Alignment::Center)
                    .push(text::body(fl!("settings-animation-open")).width(Length::Fixed(92.0)))
                    .push(
                        cosmic::widget::slider(
                            0u16..=crate::motion::MAX_ANIMATION_MS,
                            open_ms,
                            Message::PreviewOpenAnimation,
                        )
                        .step(10u16)
                        .on_release(Message::SaveAnimation),
                    )
                    .push(
                        text::body(fl!(
                            "settings-animation-ms",
                            milliseconds = open_ms.to_string()
                        ))
                        .width(Length::Fixed(56.0)),
                    ),
            )
            .push(
                row::with_capacity(3)
                    .spacing(space / 2)
                    .align_y(Alignment::Center)
                    .push(text::body(fl!("settings-animation-close")).width(Length::Fixed(92.0)))
                    .push(
                        cosmic::widget::slider(
                            0u16..=crate::motion::MAX_ANIMATION_MS,
                            close_ms,
                            Message::PreviewCloseAnimation,
                        )
                        .step(10u16)
                        .on_release(Message::SaveAnimation),
                    )
                    .push(
                        text::body(fl!(
                            "settings-animation-ms",
                            milliseconds = close_ms.to_string()
                        ))
                        .width(Length::Fixed(56.0)),
                    ),
            );

        let search = self.config.search;
        let mut sections = column::with_capacity(6)
            .spacing(space / 2)
            .push(text::title4(fl!("settings-search")));
        type Get = fn(&mut Search) -> &mut bool;
        let toggles: [(&str, Get); 5] = [
            ("toggle-windows", |s| &mut s.windows),
            ("toggle-calc", |s| &mut s.calculator),
            ("toggle-files", |s| &mut s.files),
            ("toggle-commands", |s| &mut s.commands),
            ("toggle-web", |s| &mut s.web),
        ];
        for (key, get) in toggles {
            let mut when_on = search;
            *get(&mut when_on) = true;
            let mut when_off = search;
            *get(&mut when_off) = false;
            sections = sections.push(
                row::with_capacity(2)
                    .align_y(Alignment::Center)
                    .push(text::body(fl!(key)).width(Length::Fill))
                    .push(toggler(*get(&mut { search })).on_toggle(move |on| {
                        Message::SetSearch(if on { when_on } else { when_off })
                    })),
            );
        }

        let custom_icon_path = crate::panel_icon::selected_path(&self.config.panel_icon);
        let icon_name = if custom_icon_path.is_some() {
            ""
        } else {
            self.config.panel_icon.as_str()
        };
        let icon_field =
            cosmic::widget::text_input::text_input(fl!("settings-icon-hint"), icon_name)
                .on_input(Message::SetIcon);
        let mut icon_pick = column::with_capacity(4)
            .spacing(space / 2)
            .push(text::title4(fl!("settings-icon")));
        for (name, key) in [
            ("start-here-symbolic", "icon-cosmic"),
            ("view-app-grid-symbolic", "icon-grid"),
            ("open-menu-symbolic", "icon-menu"),
        ] {
            icon_pick = icon_pick.push(radio(text::body(fl!(key)), name, Some(icon_name), |n| {
                Message::SetIcon(n.to_owned())
            }));
        }
        icon_pick = icon_pick
            .push(icon_field)
            .push(button::standard(fl!("settings-icon-browse")).on_press(Message::BrowseIconFile));
        if let Some(path) = custom_icon_path {
            icon_pick = icon_pick.push(
                row::with_capacity(2)
                    .spacing(space)
                    .align_y(Alignment::Center)
                    .push(text::caption(path.display().to_string()).width(Length::Fill))
                    .push(
                        button::standard(fl!("settings-icon-use-name"))
                            .on_press(Message::SetIcon("start-here-symbolic".into())),
                    ),
            );
        }

        let mut list_mode = column::with_capacity(4)
            .spacing(space / 2)
            .push(text::title4(fl!("settings-list-mode")));
        for (value, key) in [
            (ListMode::Az, "mode-az"),
            (ListMode::Category, "mode-category"),
            (ListMode::Folders, "mode-folders"),
        ] {
            list_mode = list_mode.push(radio(
                text::body(fl!(key)),
                value,
                Some(self.config.list_mode),
                Message::SetListMode,
            ));
        }

        let mut right_side = column::with_capacity(4)
            .spacing(space / 2)
            .push(text::title4(fl!("settings-right-side")));
        for (value, key) in [
            (RightSide::Tiles, "right-tiles"),
            (RightSide::Favourites, "right-favourites"),
            (RightSide::Recent, "right-recent"),
        ] {
            right_side = right_side.push(radio(
                text::body(fl!(key)),
                value,
                Some(self.config.right_side),
                Message::SetRightSide,
            ));
        }

        let locked = column::with_capacity(2)
            .spacing(space / 2)
            .push(
                row::with_capacity(2)
                    .align_y(Alignment::Center)
                    .push(text::body(fl!("settings-locked")).width(Length::Fill))
                    .push(toggler(self.config.locked).on_toggle(Message::SetLocked)),
            )
            .push(text::caption(fl!("settings-locked-hint")));

        let mut defaults = column::with_capacity(10)
            .spacing(space / 2)
            .push(text::title4(fl!("settings-defaults")))
            .push(text::caption(fl!("settings-defaults-hint")));
        for (n, slot) in SLOTS.into_iter().enumerate() {
            let selected = self
                .config
                .system_panel
                .app(slot)
                .and_then(|id| self.slot_ids[n].iter().position(|c| c == id))
                .map_or(0, |i| i + 1);
            defaults = defaults.push(
                row::with_capacity(3)
                    .spacing(space)
                    .align_y(Alignment::Center)
                    .push(text::body(fl!(slot_label(slot))).width(Length::FillPortion(2)))
                    .push(
                        cosmic::widget::dropdown(&self.slot_names[n], Some(selected), move |i| {
                            Message::SetDefaultApp(slot, i)
                        })
                        .width(Length::FillPortion(3)),
                    )
                    .push(
                        toggler(self.config.system_panel.shown(slot))
                            .on_toggle(move |on| Message::ShowSlot(slot, on)),
                    ),
            );
        }

        let mut hidden_app_entries: Vec<(String, String)> = self
            .config
            .hidden_app_ids
            .iter()
            .map(|id| {
                let name = self
                    .apps
                    .iter()
                    .find(|app| app.id == *id)
                    .map_or_else(|| id.clone(), |app| app.name.clone());
                (name, id.clone())
            })
            .collect();
        hidden_app_entries.sort_by_key(|(name, _)| name.to_lowercase());
        let hidden_app_rows: Element<'_, Message> = if hidden_app_entries.is_empty() {
            text::caption(fl!("settings-hidden-apps-empty")).into()
        } else {
            let mut rows = column::with_capacity(hidden_app_entries.len()).spacing(space / 2);
            for (name, id) in hidden_app_entries {
                rows = rows.push(
                    row::with_capacity(2)
                        .spacing(space)
                        .align_y(Alignment::Center)
                        .push(text::body(name).width(Length::Fill))
                        .push(
                            button::standard(fl!("settings-show-app"))
                                .on_press(Message::ShowApp(id)),
                        ),
                );
            }
            rows.into()
        };
        let hidden_apps = column::with_capacity(3)
            .spacing(space / 2)
            .push(text::title4(fl!("settings-hidden-apps")))
            .push(text::caption(fl!("settings-hidden-apps-hint")))
            .push(hidden_app_rows);

        let most_used = row::with_capacity(2)
            .align_y(Alignment::Center)
            .push(text::body(fl!("settings-most-used")).width(Length::Fill))
            .push(toggler(self.config.show_most_used).on_toggle(Message::SetMostUsed));

        let tile_names = row::with_capacity(2)
            .align_y(Alignment::Center)
            .push(text::body(fl!("settings-tile-names")).width(Length::Fill))
            .push(toggler(self.config.show_tile_names).on_toggle(Message::SetTileNames));

        let tile_colors = row::with_capacity(2)
            .align_y(Alignment::Center)
            .push(text::body(fl!("settings-tile-colors")).width(Length::Fill))
            .push(toggler(self.config.tile_colors_from_icon).on_toggle(Message::SetTileColors));

        let reset: Element<'_, Message> = if self.confirm_reset {
            row::with_capacity(3)
                .spacing(space)
                .align_y(Alignment::Center)
                .push(text::body(fl!("settings-reset-confirm")).width(Length::Fill))
                .push(button::standard(fl!("settings-cancel")).on_press(Message::AskReset(false)))
                .push(button::destructive(fl!("settings-reset-yes")).on_press(Message::Reset))
                .into()
        } else {
            column::with_capacity(2)
                .spacing(space / 2)
                .push(button::destructive(fl!("settings-reset")).on_press(Message::AskReset(true)))
                .push(text::caption(fl!("settings-reset-hint")))
                .into()
        };

        let status = match (&self.error, &self.icon_error) {
            (Some(error), _) => text::caption(fl!("settings-save-failed", reason = error.clone())),
            (None, Some(error)) => {
                text::caption(fl!("settings-icon-select-failed", reason = error.clone()))
            }
            (None, None) => text::caption(fl!("settings-saved")),
        };

        let content: Element<'_, Message> = match self.active_tab {
            SettingsTab::General => column::with_capacity(9)
                .spacing(space)
                .push(locked)
                .push(divider::horizontal::default())
                .push(position)
                .push(divider::horizontal::default())
                .push(columns)
                .push(divider::horizontal::default())
                .push(right_side)
                .push(divider::horizontal::default())
                .push(icon_pick)
                .into(),
            SettingsTab::Tiles => column::with_capacity(9)
                .spacing(space)
                .push(finish)
                .push(divider::horizontal::default())
                .push(animation)
                .push(divider::horizontal::default())
                .push(tile_names)
                .push(tile_colors)
                .push(divider::horizontal::default())
                .push(reset)
                .into(),
            SettingsTab::Search => column::with_capacity(7)
                .spacing(space)
                .push(sections)
                .push(divider::horizontal::default())
                .push(list_mode)
                .push(divider::horizontal::default())
                .push(most_used)
                .into(),
            SettingsTab::Apps => column::with_capacity(3)
                .spacing(space)
                .push(defaults)
                .push(divider::horizontal::default())
                .push(hidden_apps)
                .into(),
        };

        let mut tabs = row::with_capacity(4).spacing(space / 2);
        for (tab, label) in [
            (SettingsTab::General, fl!("settings-tab-general")),
            (SettingsTab::Tiles, fl!("settings-tab-tiles")),
            (SettingsTab::Search, fl!("settings-tab-search")),
            (SettingsTab::Apps, fl!("settings-tab-apps")),
        ] {
            let tab_button = if self.active_tab == tab {
                button::suggested(label)
            } else {
                button::standard(label)
            };
            tabs = tabs.push(
                tab_button
                    .on_press(Message::SelectTab(tab))
                    .width(Length::Fill),
            );
        }

        let footer = column::with_capacity(2)
            .spacing(space / 2)
            .padding(space)
            .push(status)
            .push(
                row::with_capacity(2)
                    .push(cosmic::widget::Space::new().width(Length::Fill))
                    .push(button::suggested(fl!("close")).on_press(Message::Close)),
            );

        container(
            column::with_capacity(5)
                .push(container(tabs).padding(space))
                .push(divider::horizontal::default())
                .push(scrollable(container(content).padding(space)).height(Length::Fill))
                .push(divider::horizontal::default())
                .push(footer),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

/// Window settings for `--settings`.
pub fn window_settings() -> cosmic::app::Settings {
    cosmic::app::Settings::default()
        .size(cosmic::iced::Size::new(WINDOW_WIDTH, WINDOW_HEIGHT))
        .resizable(Some(8.0))
        .debug(false)
}

/// Spawn this binary with `--settings`. A separate process, because an
/// applet is a layer-shell client and a normal window does not belong in its
/// event loop.
pub fn open_window(activation_token: Option<&str>) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|err| err.to_string())?;
    let mut command = std::process::Command::new(executable);
    command.arg("--settings");
    if let Some(token) = activation_token {
        command.env("XDG_ACTIVATION_TOKEN", token);
    }
    crate::process::spawn_and_reap(command)
        .map(|_| ())
        .map_err(|err| err.to_string())
}
