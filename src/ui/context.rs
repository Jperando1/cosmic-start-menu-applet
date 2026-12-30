//! The right-click menu for an app row or a tile.

use cosmic::iced::{Alignment, Length};
use cosmic::widget::{
    button, column, container, divider, icon, row, scrollable, text, tooltip, Space,
};
use cosmic::Element;

use crate::app::{Context, Message, Target};
use crate::apps::App;
use crate::config::{Config, TileRef, TileSize, THEME_TILE_COLOR};
use crate::fl;
use crate::ui::{menu_card, parse_hex, quiet_button, row_radius, theme_tile_color, thin_scroll};

fn item<'a>(icon_name: &'static str, label: String, msg: Message) -> Element<'a, Message> {
    button::custom(
        row::with_children(vec![
            icon::from_name(icon_name).size(16).into(),
            text::body(label).into(),
        ])
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .class(quiet_button())
    .padding([7, 10])
    .width(Length::Fill)
    .on_press(msg)
    .into()
}

fn checked<'a>(label: String, on: bool, msg: Message) -> Element<'a, Message> {
    button::custom(
        row::with_children(vec![
            text::body(label).into(),
            Space::new().width(Length::Fill).into(),
            if on {
                icon::from_name("object-select-symbolic").size(14).into()
            } else {
                Space::new().width(14).into()
            },
        ])
        .align_y(Alignment::Center),
    )
    .class(quiet_button())
    .padding([7, 10])
    .width(Length::Fill)
    .on_press(msg)
    .into()
}

fn label<'a>(s: String) -> Element<'a, Message> {
    container(text::caption(s)).padding([6, 10, 2, 10]).into()
}

/// The Windows 10 tile palette, near enough. The theme-adaptive neutral and
/// automatic app-colour choices precede the fixed colours.
const SWATCHES: &[(&str, &str)] = &[
    ("#E81123", "tile-colour-red"),
    ("#F7630C", "tile-colour-orange"),
    ("#FFB900", "tile-colour-yellow"),
    ("#107C10", "tile-colour-green"),
    ("#00B7C3", "tile-colour-cyan"),
    ("#0078D7", "tile-colour-blue"),
    ("#886CE4", "tile-colour-purple"),
    ("#4A4A4A", "tile-colour-grey"),
];

const SWATCH: f32 = 22.0;

/// One colour well: filled with its colour, ringed when it is the tile's.
fn swatch<'a>(
    at: TileRef,
    hex: Option<&'static str>,
    current: bool,
    label: String,
) -> Element<'a, Message> {
    let fill = hex.and_then(parse_hex);
    tooltip(
        button::custom(Space::new())
            .class(button::ButtonClass::Custom {
                active: Box::new(move |_f, theme| swatch_style(theme, fill, current, false)),
                disabled: Box::new(move |theme| swatch_style(theme, fill, current, false)),
                hovered: Box::new(move |_f, theme| swatch_style(theme, fill, current, true)),
                pressed: Box::new(move |_f, theme| swatch_style(theme, fill, current, true)),
            })
            .padding(0)
            .width(Length::Fixed(SWATCH))
            .height(Length::Fixed(SWATCH))
            .on_press(Message::TileColor(at, hex.map(str::to_owned))),
        text::body(label),
        tooltip::Position::Top,
    )
    .into()
}

fn theme_swatch<'a>(at: TileRef, current: bool) -> Element<'a, Message> {
    tooltip(
        button::custom(Space::new())
            .class(button::ButtonClass::Custom {
                active: Box::new(move |_f, theme| {
                    swatch_style(theme, Some(theme_tile_color(theme)), current, false)
                }),
                disabled: Box::new(move |theme| {
                    swatch_style(theme, Some(theme_tile_color(theme)), current, false)
                }),
                hovered: Box::new(move |_f, theme| {
                    swatch_style(theme, Some(theme_tile_color(theme)), current, true)
                }),
                pressed: Box::new(move |_f, theme| {
                    swatch_style(theme, Some(theme_tile_color(theme)), current, true)
                }),
            })
            .padding(0)
            .width(Length::Fixed(SWATCH))
            .height(Length::Fixed(SWATCH))
            .on_press(Message::TileColor(at, Some(THEME_TILE_COLOR.into()))),
        text::body(fl!("tile-colour-theme")),
        tooltip::Position::Top,
    )
    .into()
}

fn swatch_style(
    theme: &cosmic::Theme,
    fill: Option<cosmic::iced::Color>,
    current: bool,
    hovered: bool,
) -> button::Style {
    let cosmic = theme.cosmic();
    // The blank well shows as an outline; a ring marks the tile's own pick,
    // and hover thickens the edge so the wells answer the pointer.
    let edge = if current {
        cosmic.accent_color().into()
    } else {
        cosmic
            .background(theme.transparent)
            .component
            .divider
            .into()
    };
    button::Style {
        background: fill.map(cosmic::iced::Background::Color),
        border_radius: row_radius(theme).into(),
        border_width: if current || hovered { 2.0 } else { 1.0 },
        border_color: edge,
        ..button::Style::new()
    }
}

pub fn view<'a>(
    ctx: &Context,
    apps: &'a [App],
    config: &'a Config,
    favs: &[String],
    edit: crate::ui::tiles::Edit,
) -> Option<Element<'a, Message>> {
    let mut items: Vec<Element<'a, Message>> = Vec::new();
    match ctx.target {
        Target::App(i) => {
            let app = apps.get(i)?;
            items.push(if config.is_pinned(&app.id) {
                item(
                    "view-pin-symbolic",
                    fl!("ctx-unpin"),
                    Message::Unpin(app.id.clone()),
                )
            } else {
                item(
                    "view-pin-symbolic",
                    fl!("ctx-pin"),
                    Message::Pin(app.id.clone()),
                )
            });
            let (icon_name, label_key, hidden) = if config.is_app_hidden(&app.id) {
                ("view-reveal-symbolic", "ctx-show-in-list", false)
            } else {
                ("view-conceal-symbolic", "ctx-hide-from-list", true)
            };
            items.push(item(
                icon_name,
                fl!(label_key),
                Message::SetAppHidden(app.id.clone(), hidden),
            ));
            items.push(if favs.contains(&app.id) {
                item(
                    "starred-symbolic",
                    fl!("fav-remove"),
                    Message::RemoveFavourite(app.id.clone()),
                )
            } else {
                item(
                    "non-starred-symbolic",
                    fl!("fav-add"),
                    Message::AddFavourite(app.id.clone()),
                )
            });
            if !app.actions.is_empty() {
                items.push(divider::horizontal::light().into());
                for (k, action) in app.actions.iter().enumerate() {
                    items.push(item(
                        "media-playback-start-symbolic",
                        action.name.clone(),
                        Message::RunAction(i, k),
                    ));
                }
            }
        }
        Target::TileBackground(group) => {
            if !edit.on {
                return None;
            }
            let picked_app = edit
                .picked
                .and_then(|(g, t)| config.groups.get(g).and_then(|g| g.tiles.get(t)))
                .is_some_and(|tile| tile.app_id().is_some());
            let key = if picked_app {
                "folder-create-with-tile"
            } else {
                "folder-add"
            };
            items.push(item(
                "folder-symbolic",
                fl!(key),
                Message::AddTileFolder(group),
            ));
            if !config.has_media_tile() && edit.picked.is_none() {
                items.push(item(
                    "audio-x-generic-symbolic",
                    fl!("media-add"),
                    Message::AddMediaTile(group),
                ));
            }
        }
        Target::Tile((g, t)) => {
            let tile = config.groups.get(g)?.tiles.get(t)?;
            if tile.is_media() {
                items.push(item(
                    "user-trash-symbolic",
                    fl!("media-remove"),
                    Message::RemoveMediaTile((g, t)),
                ));
                return Some(
                    container(column::with_children(items).spacing(1))
                        .padding(6)
                        .width(Length::Fixed(220.0))
                        .class(menu_card())
                        .into(),
                );
            }
            if tile.is_folder() {
                items.push(item(
                    "document-edit-symbolic",
                    fl!("ctx-rename"),
                    Message::RenameTile((g, t)),
                ));
                items.push(item(
                    "user-trash-symbolic",
                    fl!("folder-remove"),
                    Message::RemoveTileFolder((g, t)),
                ));
                if edit.on {
                    let mut remove_items = Vec::new();
                    if let Some(children) = tile.folder_tiles() {
                        for child in children {
                            let Some(app_id) = child.app_id() else {
                                continue;
                            };
                            let name = child
                                .label
                                .as_deref()
                                .or_else(|| {
                                    apps.iter()
                                        .find(|app| app.id == app_id)
                                        .map(|app| app.name.as_str())
                                })
                                .unwrap_or(app_id);
                            remove_items.push(item(
                                "user-trash-symbolic",
                                name.to_owned(),
                                Message::Unpin(app_id.to_owned()),
                            ));
                        }
                    }
                    if !remove_items.is_empty() {
                        items.push(divider::horizontal::light().into());
                        items.push(label(fl!("folder-unpin-apps")));
                        items.push(
                            thin_scroll(scrollable(column::with_children(remove_items).spacing(1)))
                                .height(Length::Fixed(180.0))
                                .into(),
                        );
                    }
                }
                return Some(
                    container(column::with_children(items).spacing(1))
                        .padding(6)
                        .width(Length::Fixed(220.0))
                        .class(menu_card())
                        .into(),
                );
            }
            items.push(item(
                "view-pin-symbolic",
                fl!("ctx-unpin"),
                Message::Unpin(tile.app_id()?.to_owned()),
            ));
            items.push(item(
                "document-edit-symbolic",
                fl!("ctx-rename"),
                Message::RenameTile((g, t)),
            ));
            if edit.on {
                items.push(divider::horizontal::light().into());
                items.push(label(fl!("ctx-colour")));
                let current = tile.color.as_deref();
                let mut wells: Vec<Element<'a, Message>> = vec![
                    theme_swatch((g, t), current == Some(THEME_TILE_COLOR)),
                    swatch((g, t), None, current.is_none(), fl!("tile-colour-auto")),
                ];
                wells.extend(SWATCHES.iter().map(|&(hex, label)| {
                    swatch((g, t), Some(hex), current == Some(hex), fl!(label))
                }));
                let mut colour_rows = column::with_capacity(2).spacing(4);
                let mut wells = wells.into_iter().peekable();
                while wells.peek().is_some() {
                    let mut r = row::with_capacity(5).spacing(4);
                    for _ in 0..5 {
                        if let Some(w) = wells.next() {
                            r = r.push(w);
                        }
                    }
                    colour_rows = colour_rows.push(r);
                }
                items.push(container(colour_rows).padding([2, 10, 4, 10]).into());
                items.push(if tile.image.is_some() {
                    item(
                        "image-x-generic-symbolic",
                        fl!("ctx-image-change"),
                        Message::EditTileImage((g, t)),
                    )
                } else {
                    item(
                        "image-x-generic-symbolic",
                        fl!("ctx-image-set"),
                        Message::EditTileImage((g, t)),
                    )
                });
                if tile.image.is_some() {
                    items.push(item(
                        "edit-clear-symbolic",
                        fl!("ctx-image-remove"),
                        Message::ClearTileImage((g, t)),
                    ));
                    items.push(label(fl!("ctx-image-motion")));
                    for (motion, key) in [
                        (crate::tilemotion::Motion::Loop, "motion-loop"),
                        (crate::tilemotion::Motion::Once, "motion-once"),
                        (
                            crate::tilemotion::Motion::OnHighlight,
                            "motion-on-highlight",
                        ),
                    ] {
                        items.push(checked(
                            fl!(key),
                            tile.motion == motion,
                            Message::SetTileMotion((g, t), motion),
                        ));
                    }
                    items.push(checked(
                        fl!("ctx-icon-over-image"),
                        tile.icon_over_image,
                        Message::SetTileIconOverImage((g, t), !tile.icon_over_image),
                    ));
                }
                items.push(divider::horizontal::light().into());
                items.push(label(fl!("ctx-resize")));
                for (size, key) in [
                    (TileSize::Small, "size-small"),
                    (TileSize::Medium, "size-medium"),
                    (TileSize::Wide, "size-wide"),
                ] {
                    items.push(checked(
                        fl!(key),
                        tile.size == size,
                        Message::Resize((g, t), size),
                    ));
                }
                items.push(divider::horizontal::light().into());
                items.push(label(fl!("ctx-move")));
                for (other, group) in config.groups.iter().enumerate() {
                    if other != g {
                        items.push(item(
                            "go-next-symbolic",
                            group.name.clone(),
                            Message::MoveToGroup((g, t), other),
                        ));
                    }
                }
                items.push(item(
                    "list-add-symbolic",
                    fl!("ctx-new-group"),
                    Message::NewGroupWith((g, t)),
                ));
            }
        }
    }
    Some(
        container(column::with_children(items).spacing(1))
            .padding(6)
            .width(Length::Fixed(220.0))
            .class(menu_card())
            .into(),
    )
}
