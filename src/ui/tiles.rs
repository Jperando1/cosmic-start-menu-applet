//! The right-hand column: pinned tiles in named groups.
//!
//! Each group is a heading over a fixed-size box in which every tile is
//! pinned at the position `tile_layout::pack` gives it. Absolute placement
//! rather than `Grid`, which collapses Fill children and misplaces spans.

use std::collections::HashSet;

use cosmic::desktop::IconSourceExt;
use cosmic::iced::widget::{pin, stack};
use cosmic::iced::{Alignment, Length, Point};
use cosmic::widget::{
    button, column, container, divider, icon, mouse_area, popover, row, scrollable, text,
    text_input, tooltip, Space,
};
use cosmic::Element;

use crate::app::{Message, Target, TileField};
use crate::apps::App;
use crate::config::{Config, RightSide, Tile, TileFinish, TileRef, TileSize, THEME_TILE_COLOR};
use crate::fl;
use crate::tile_layout;
use crate::ui::{
    colored_tile_class, header_text, image_tile_class, menu_card, parse_hex, quiet_button,
    selected_button, thin_scroll, tile_button_class, tile_container_class, Spacing, SCROLL_GUTTER,
};

/// One grid cell. Small tiles are one cell, Medium 2×2, Wide 4×2. Every
/// tile is a whole number of these, so no tile is ever sized by its label
/// and every row in a group shares the same column edges. Trimmed from 46
/// to 42 so the wider app list does not push the popup past ~770 px.
pub const CELL: f32 = 42.0;

/// How far below a tile's top edge its icon starts.
const TILE_TOP: u16 = 16;
/// Inset of a tile's name from the left and bottom edges.
const TILE_INSET: u16 = 8;
/// Air above and below a group heading.
const HEADING_ABOVE: u16 = 20;
const HEADING_BELOW: u16 = 10;
/// Icon sizes: a 1×1 tile carries the icon alone, so it gets a bigger one
/// than the icon-over-a-name layout a 2×2 uses.
const ICON_SMALL: u16 = 32;
const ICON_LARGE: u16 = 48;

fn span(cells: u16, gap: f32) -> f32 {
    CELL * f32::from(cells) + gap * f32::from(cells.saturating_sub(1))
}

/// The width a group's grid takes, for sizing the column.
pub fn grid_width(spacing: Spacing, cells: u16) -> f32 {
    span(cells, f32::from(spacing.gap))
}

/// The whole right-hand column: the grid plus a gutter the scroll thumb
/// lives in. Reserved here *and* padded inside the scroll view, because an
/// overlay thumb otherwise draws straight over the rightmost tiles and
/// makes them read as clipped.
pub fn column_width(spacing: Spacing, cells: u16) -> f32 {
    grid_width(spacing, cells) + f32::from(SCROLL_GUTTER)
}

/// The rename input's id, so opening it can focus it.
pub fn rename_input_id() -> cosmic::widget::Id {
    cosmic::widget::Id::new("tile-rename")
}

/// Edit mode: tiles can be dragged or picked up and dropped instead of launched.
#[derive(Debug, Clone, Copy, Default)]
pub struct Edit {
    pub on: bool,
    pub picked: Option<TileRef>,
}

/// Everything one tile needs to draw itself.
struct TileArgs<'a> {
    at: TileRef,
    app: &'a App,
    /// The user's label if set, else the app's name.
    name: &'a str,
    size: TileSize,
    dims: (f32, f32),
    finish: TileFinish,
    /// The tile's own fill, already parsed, over the finish.
    color: Option<cosmic::iced::Color>,
    /// Whether the tile uses the theme-adaptive neutral fill.
    theme_color: bool,
    /// A picture behind the tile, when its file exists.
    image: Option<&'a str>,
    /// The icon's brand colour, for an auto fill when enabled and the tile
    /// sets no colour or picture of its own.
    brand: Option<cosmic::iced::Color>,
    /// The tile radius the picture is masked to, from the theme.
    radius: f32,
    /// Whether auto brand fills are on.
    from_icon: bool,
    /// The decoded animated GIF, if the tile's picture is one. One-frame
    /// animations are drawn through the still path instead.
    animation: Option<std::sync::Arc<crate::gif::Animation>>,
    /// How the GIF plays — only read when `animation` is set.
    motion: crate::tilemotion::Motion,
    /// Whether the menu is open and visible: GIFs only animate then.
    visible: bool,
    /// Whether this tile is highlighted — pointer or keyboard — for
    /// `Motion::OnHighlight` and for the pure helper's context.
    highlighted: bool,
    /// How long this tile's animation clock has been running, from
    /// `App::tile_elapsed`. Zero means draw the first frame.
    anim_elapsed: std::time::Duration,
    /// Whether to draw the app icon over a tile that has a picture. A tile
    /// without a picture always shows its icon.
    icon_over_image: bool,
    /// Whether Medium and Wide tiles draw their name.
    show_name: bool,
    edit: Edit,
    /// The field and draft text while this tile's inline input is open.
    renaming: Option<(TileField, &'a str)>,
    /// Whether the keyboard highlight is on this tile.
    focus: bool,
}

struct FolderArgs<'a> {
    at: TileRef,
    name: &'a str,
    size: TileSize,
    dims: (f32, f32),
    finish: TileFinish,
    edit: Edit,
    renaming: Option<(TileField, &'a str)>,
    focus: bool,
    open: bool,
    folder_tiles: &'a [Tile],
    apps: &'a [App],
}

/// Whether a tile with the given state draws its app icon over its background.
///
/// A tile with no picture always shows its icon; a tile with a picture shows
/// it only when the user has turned it on. This is the pure rule — the UI
/// mirrors it.
pub fn icon_visible(has_image: bool, icon_over_image: bool) -> bool {
    !has_image || icon_over_image
}

/// Which source paints a tile, in precedence order: a picture wins over
/// everything, then the tile's own colour, then the icon's brand colour when
/// that is turned on and the icon has one, and otherwise the theme's finish.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    Image,
    /// The tile's explicit `color`.
    Explicit,
    /// The icon's brand colour.
    Auto,
    /// The theme's finish.
    Finish,
}

pub fn tile_fill(has_image: bool, has_color: bool, has_brand: bool, from_icon: bool) -> Fill {
    if has_image {
        Fill::Image
    } else if has_color {
        Fill::Explicit
    } else if from_icon && has_brand {
        Fill::Auto
    } else {
        Fill::Finish
    }
}

fn tile<'a>(args: TileArgs<'a>) -> Element<'a, Message> {
    let TileArgs {
        at,
        app,
        name,
        size,
        dims: (w, h),
        finish,
        color,
        theme_color,
        image,
        brand,
        radius,
        from_icon,
        animation,
        motion,
        visible,
        highlighted,
        anim_elapsed,
        icon_over_image,
        show_name,
        edit,
        renaming,
        focus,
    } = args;
    let has_image = image.is_some();
    let show_icon = icon_visible(has_image, icon_over_image);
    let glyph: Element<'a, Message> = if show_icon {
        icon(app.icon.as_cosmic_icon())
            .size(match size {
                TileSize::Small => ICON_SMALL,
                TileSize::Medium | TileSize::Wide => ICON_LARGE,
            })
            .into()
    } else {
        // Still occupies the same slot, so the name below sits where it did
        // before — swapping to a Space keeps spacing stable.
        Space::new()
            .width(Length::Fixed(0.0))
            .height(Length::Fixed(0.0))
            .into()
    };
    // Mid-edit the tile is the input, whatever its size.
    if let Some((field, draft)) = renaming {
        let placeholder = match field {
            TileField::Label => fl!("tile-name"),
            TileField::Image => fl!("tile-image"),
        };
        let input = text_input::text_input(placeholder, draft)
            .id(rename_input_id())
            .on_input(Message::RenameText)
            .on_submit(|_| Message::RenameDone);
        return container(input)
            .center_y(Length::Fixed(h))
            .width(Length::Fixed(w))
            .into();
    }
    let content: Element<'a, Message> = if !show_icon && !show_name {
        // The picture is the whole tile.
        Space::new().width(Length::Fill).height(Length::Fill).into()
    } else {
        match size {
            TileSize::Small => container(glyph).center(Length::Fill).into(),
            // Name along the bottom edge, icon centred above it, as Windows does.
            TileSize::Medium | TileSize::Wide if show_name => column::with_children(vec![
                container(glyph)
                    .center_x(Length::Fill)
                    .padding([TILE_TOP, 0, 0, 0])
                    .into(),
                Space::new().height(Length::Fill).into(),
                container(
                    text::caption(name)
                        .font(cosmic::font::semibold())
                        .wrapping(cosmic::iced::widget::text::Wrapping::None),
                )
                .padding([0, TILE_INSET, TILE_INSET, TILE_INSET])
                .width(Length::Fill)
                .center_x(Length::Fill)
                .into(),
            ])
            .align_x(Alignment::Start)
            .into(),
            TileSize::Medium | TileSize::Wide => container(glyph).center(Length::Fill).into(),
        }
    };
    let fill = tile_fill(
        image.is_some(),
        color.is_some() || theme_color,
        brand.is_some(),
        from_icon,
    );
    let class = if edit.picked == Some(at) || focus {
        // The same accent tint a highlighted list row wears, so one
        // highlight reads the same wherever it is.
        selected_button()
    } else if edit.on {
        // An edge on every tile says "these move now" without a new colour.
        tile_button_class(TileFinish::Outline)
    } else {
        match fill {
            Fill::Image => image_tile_class(),
            Fill::Explicit if theme_color => tile_button_class(TileFinish::Solid),
            Fill::Explicit => colored_tile_class(color.unwrap()),
            Fill::Auto => colored_tile_class(brand.unwrap()),
            Fill::Finish => tile_button_class(finish),
        }
    };
    // Clipped to the tile: a square-canvas icon (OpenTTD's diamond, say)
    // otherwise draws past the fill and makes the grid look ragged.
    let content = container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .clip(true);
    let button = button::custom(content)
        .class(class)
        .padding(0)
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .on_press_maybe((!edit.on).then(|| Message::LaunchId(app.id.clone())));
    // The picture sits in a layer under the button, masked to the tile's
    // rounded corners: a rectangular `clip` left its square corners poking
    // past the radius. A decode failure falls back to the raw path, which at
    // least shows something rather than an empty tile. An animated GIF picks
    // its current frame off the cached decode; the still path is the
    // fallback when a GIF decode fails or the file is a static picture.
    let button: Element<'a, Message> = match image {
        Some(path) => {
            let handle = animation
                .as_deref()
                .and_then(|a| {
                    let frame = crate::tilemotion::frame(
                        motion,
                        crate::tilemotion::Context {
                            menu_open: visible,
                            highlighted,
                        },
                        a.frames.len(),
                        &a.delays,
                        anim_elapsed,
                    );
                    a.frames.get(frame).cloned()
                })
                .or_else(|| crate::tileimage::masked(path, w, h, radius))
                .unwrap_or_else(|| cosmic::widget::image::Handle::from_path(path));
            let picture = cosmic::widget::image(handle)
                .content_fit(cosmic::iced::ContentFit::Cover)
                .width(Length::Fixed(w))
                .height(Length::Fixed(h));
            stack(vec![picture.into(), button.into()]).into()
        }
        None => button.into(),
    };
    let area = mouse_area(button).on_right_press(Message::OpenContext(Target::Tile(at)));
    if edit.on {
        area.on_press(Message::TilePointerPressed(at)).into()
    } else {
        area.into()
    }
}

fn media_button<'a>(
    state: Option<&crate::media::State>,
    command: crate::media::Command,
    icon_name: &'static str,
    tooltip_text: String,
    enabled: bool,
) -> Element<'a, Message> {
    let on_press = state
        .filter(|_| enabled)
        .map(|state| Message::MediaCommand(state.service.clone(), command));
    let button = button::custom(icon::from_name(icon_name).size(16))
        .class(quiet_button())
        .padding([3, 5])
        .on_press_maybe(on_press);
    tooltip(button, text::body(tooltip_text), tooltip::Position::Top).into()
}

fn media_tile<'a>(
    at: TileRef,
    dims: (f32, f32),
    finish: TileFinish,
    edit: Edit,
    focus: bool,
    state: Option<&crate::media::State>,
) -> Element<'a, Message> {
    const ART_SIZE: f32 = 60.0;
    let (width, height) = dims;
    let art: Element<'a, Message> = match state.and_then(|media| media.art_path.as_deref()) {
        Some(path) => {
            let handle = crate::tileimage::masked(path, ART_SIZE, ART_SIZE, 10.0)
                .unwrap_or_else(|| cosmic::widget::image::Handle::from_path(path));
            cosmic::widget::image(handle)
                .content_fit(cosmic::iced::ContentFit::Cover)
                .width(Length::Fixed(ART_SIZE))
                .height(Length::Fixed(ART_SIZE))
                .into()
        }
        None => container(icon::from_name("audio-x-generic-symbolic").size(32))
            .width(Length::Fixed(ART_SIZE))
            .height(Length::Fixed(ART_SIZE))
            .center(Length::Fill)
            .into(),
    };
    let title = state
        .and_then(|media| media.title.as_deref())
        .filter(|title| !title.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| fl!("media-nothing-playing"));
    let subtitle = state
        .and_then(|media| {
            media
                .artist
                .as_deref()
                .filter(|artist| !artist.is_empty())
                .or_else(|| media.album.as_deref().filter(|album| !album.is_empty()))
        })
        .map(str::to_owned)
        .unwrap_or_else(|| {
            if state.is_some() {
                fl!("media-unknown-artist")
            } else {
                fl!("media-start-playback")
            }
        });
    let controls = row::with_children(vec![
        media_button(
            state,
            crate::media::Command::Previous,
            "media-skip-backward-symbolic",
            fl!("media-previous"),
            state.is_some_and(|media| media.can_previous),
        ),
        media_button(
            state,
            crate::media::Command::PlayPause,
            if state.is_some_and(|media| media.playing) {
                "media-playback-pause-symbolic"
            } else {
                "media-playback-start-symbolic"
            },
            fl!("media-play-pause"),
            state.is_some_and(|media| media.can_toggle),
        ),
        media_button(
            state,
            crate::media::Command::Next,
            "media-skip-forward-symbolic",
            fl!("media-next"),
            state.is_some_and(|media| media.can_next),
        ),
    ])
    .align_y(Alignment::Center);
    let title = text::caption(title)
        .font(cosmic::font::semibold())
        .wrapping(cosmic::iced::widget::text::Wrapping::None)
        .into();
    let subtitle = text::caption(subtitle)
        .wrapping(cosmic::iced::widget::text::Wrapping::None)
        .into();
    let details = if edit.on {
        column::with_children(vec![title, subtitle]).spacing(2)
    } else {
        column::with_children(vec![
            title,
            subtitle,
            Space::new().height(Length::Fill).into(),
            controls.into(),
        ])
    }
    .width(Length::Fill)
    .height(Length::Fill);
    let content = row::with_children(vec![art, details.into()])
        .spacing(8)
        .align_y(Alignment::Center);
    let card = container(content)
        .padding(6)
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .clip(true)
        .class(tile_container_class(
            finish,
            focus || edit.picked == Some(at),
        ));
    if edit.on {
        button::custom(card)
            .class(if edit.picked == Some(at) || focus {
                selected_button()
            } else {
                tile_button_class(finish)
            })
            .padding(0)
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .on_press_maybe(None)
            .into()
    } else {
        card.into()
    }
}

fn folder_popup<'a>(name: &'a str, tiles: &'a [Tile], apps: &'a [App]) -> Element<'a, Message> {
    const COLUMNS: usize = 3;
    const CELL_HEIGHT: f32 = 76.0;
    const GAP: f32 = 4.0;

    let entries: Vec<(&App, &str)> = tiles
        .iter()
        .filter_map(|tile| {
            tile.app_id()
                .and_then(|id| apps.iter().find(|app| app.id == id))
                .map(|app| (app, tile.label.as_deref().unwrap_or(&app.name)))
        })
        .collect();
    let contents: Element<'a, Message> = if entries.is_empty() {
        text::caption(fl!("folder-empty")).into()
    } else {
        let mut grid = column::with_capacity(entries.len().div_ceil(COLUMNS)).spacing(GAP);
        for chunk in entries.chunks(COLUMNS) {
            let mut cells = row::with_capacity(COLUMNS).spacing(GAP);
            for &(app, label) in chunk {
                cells = cells.push(
                    button::custom(
                        column::with_children(vec![
                            icon(app.icon.as_cosmic_icon()).size(36).into(),
                            text::caption(label)
                                .wrapping(cosmic::iced::widget::text::Wrapping::None)
                                .into(),
                        ])
                        .spacing(3)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                    )
                    .class(quiet_button())
                    .padding([6, 2])
                    .width(Length::Fill)
                    .height(Length::Fixed(CELL_HEIGHT))
                    .on_press(Message::LaunchId(app.id.clone())),
                );
            }
            for _ in chunk.len()..COLUMNS {
                cells = cells.push(
                    Space::new()
                        .width(Length::Fill)
                        .height(Length::Fixed(CELL_HEIGHT)),
                );
            }
            grid = grid.push(cells);
        }
        let visible_height = CELL_HEIGHT * 3.0 + GAP * 2.0;
        thin_scroll(scrollable(container(grid).width(Length::Fill)))
            .height(Length::Fixed(visible_height))
            .into()
    };
    container(
        column::with_capacity(3)
            .spacing(6)
            .push(
                container(text::title4(name))
                    .width(Length::Fill)
                    .center_x(Length::Fill),
            )
            .push(divider::horizontal::default())
            .push(contents),
    )
    .padding(8)
    .width(Length::Fixed(250.0))
    .class(menu_card())
    .into()
}

fn folder_icon_grid<'a>(
    tiles: &'a [Tile],
    apps: &'a [App],
    dims: (f32, f32),
    empty_icon_size: u16,
) -> Element<'a, Message> {
    let preview_apps = tiles
        .iter()
        .filter_map(|tile| {
            tile.app_id()
                .and_then(|id| apps.iter().find(|app| app.id == id))
        })
        .take(4)
        .collect::<Vec<_>>();
    if preview_apps.is_empty() {
        return icon::from_name("folder-symbolic")
            .size(empty_icon_size)
            .into();
    }

    let (w, h) = dims;
    let spacing = (w.min(h) * 0.06).round().max(2.0);
    let edge_margin = spacing * 2.0;
    let icon_gap = spacing / 6.0;
    let grid_width = w - edge_margin * 2.0;
    let grid_height = h - edge_margin * 2.0;
    let cell_width = (grid_width - icon_gap) / 2.0;
    let cell_height = (grid_height - icon_gap) / 2.0;
    let icon_size = cell_width.min(cell_height).floor() as u16;
    let cell = |index: usize| -> Element<'a, Message> {
        let glyph: Element<'a, Message> = match preview_apps.get(index) {
            Some(app) => icon(app.icon.as_cosmic_icon()).size(icon_size).into(),
            None => Space::new()
                .width(Length::Fixed(f32::from(icon_size)))
                .height(Length::Fixed(f32::from(icon_size)))
                .into(),
        };
        container(glyph)
            .width(Length::Fixed(cell_width))
            .height(Length::Fixed(cell_height))
            .center(Length::Fill)
            .into()
    };
    column::with_children(vec![
        row::with_children(vec![cell(0), cell(1)])
            .spacing(icon_gap)
            .into(),
        row::with_children(vec![cell(2), cell(3)])
            .spacing(icon_gap)
            .into(),
    ])
    .spacing(icon_gap)
    .into()
}

fn folder_tile<'a>(args: FolderArgs<'a>) -> Element<'a, Message> {
    let FolderArgs {
        at,
        name,
        size,
        dims: (w, h),
        finish,
        edit,
        renaming,
        focus,
        open,
        folder_tiles,
        apps,
    } = args;
    if let Some((TileField::Label, draft)) = renaming {
        let input = text_input::text_input(fl!("tile-name"), draft)
            .id(rename_input_id())
            .on_input(Message::RenameText)
            .on_submit(|_| Message::RenameDone);
        return container(input)
            .width(Length::Fixed(w))
            .height(Length::Fixed(h))
            .into();
    }
    let empty_icon_size = match size {
        TileSize::Small => ICON_SMALL,
        TileSize::Medium | TileSize::Wide => ICON_LARGE,
    };
    let preview = folder_icon_grid(folder_tiles, apps, (w, h), empty_icon_size);
    let content = container(preview)
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .center(Length::Fill);
    let class = if edit.picked == Some(at) || focus {
        selected_button()
    } else if edit.on {
        tile_button_class(TileFinish::Outline)
    } else {
        tile_button_class(finish)
    };
    let button = button::custom(
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true),
    )
    .class(class)
    .padding(0)
    .width(Length::Fixed(w))
    .height(Length::Fixed(h))
    .on_press_maybe((!edit.on).then_some(Message::ToggleTileFolder(at)));
    let trigger = mouse_area(button).on_right_press(Message::OpenContext(Target::Tile(at)));
    let trigger = if edit.on {
        trigger.on_press(Message::TilePointerPressed(at))
    } else {
        trigger
    };
    let mut popup = popover(trigger)
        .position(cosmic::widget::popover::Position::Bottom)
        .on_close(Message::CloseTileFolder);
    if open && !edit.on {
        popup = popup.popup(folder_popup(name, folder_tiles, apps));
    }
    popup.into()
}

fn heading<'a>(g: usize, name: &'a str, spacing: Spacing, edit: Edit) -> Element<'a, Message> {
    let pad = [spacing.section, 0, spacing.pad_y, 2];
    if !edit.on {
        // Full opacity, unlike a letter header: a group name is a title the
        // tiles under it belong to, not an index marker.
        return container(header_text(name))
            .padding([HEADING_ABOVE, 0, HEADING_BELOW, 2])
            .into();
    }
    if edit.picked.is_some() {
        return container(
            button::custom(
                row::with_children(vec![
                    text::heading(name).into(),
                    Space::new().width(Length::Fill).into(),
                    text::caption(fl!("drop-here")).into(),
                ])
                .align_y(Alignment::Center),
            )
            .class(selected_button())
            .padding([4, 8])
            .width(Length::Fill)
            .on_press(Message::DropEnd(g)),
        )
        .padding(pad)
        .into();
    }
    container(
        row::with_children(vec![
            text_input::text_input(fl!("group-name"), name)
                .on_input(move |v| Message::RenameGroup(g, v))
                .width(Length::Fill)
                .into(),
            button::icon(icon::from_name("user-trash-symbolic"))
                .tooltip(fl!("group-remove"))
                .on_press(Message::RemoveGroup(g))
                .into(),
        ])
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding(pad)
    .into()
}

/// Everything the right-hand column needs, borrowed from the app state.
pub struct RightView<'a> {
    pub config: &'a Config,
    pub apps: &'a [App],
    pub spacing: Spacing,
    pub edit: Edit,
    pub favs: &'a [String],
    pub recent: &'a [String],
    pub menu_open: bool,
    pub open_tile_folder: Option<TileRef>,
    pub context_open: bool,
    /// A tile field mid-edit, with the text as typed so far.
    pub renaming: Option<&'a (TileRef, TileField, String)>,
    /// The tile the keyboard highlight is on, if it is in this column.
    pub focus: Option<TileRef>,
    /// The theme's tile radius, for masking tile pictures to it.
    pub radius: f32,
    /// Whether the menu is on screen for the user: GIFs animate only then.
    pub menu_visible: bool,
    /// The tile the pointer is currently over, if any.
    pub hover: Option<TileRef>,
    pub media: Option<&'a crate::media::State>,
}

fn side_key(side: RightSide) -> &'static str {
    match side {
        RightSide::Tiles => "right-tiles",
        RightSide::Favourites if crate::i18n::is_us_english() => "right-favorites",
        RightSide::Favourites => "right-favourites",
        RightSide::Recent => "right-recent",
    }
}

/// The "Tiles ▾" switch at the top of the column.
fn side_switch<'a>(side: RightSide, open: bool) -> Element<'a, Message> {
    let label = row::with_children(vec![
        text::body(fl!(side_key(side))).into(),
        icon::from_name("pan-down-symbolic").size(12).into(),
    ])
    .spacing(4)
    .align_y(Alignment::Center);
    let switch = button::custom(label)
        .class(quiet_button())
        .padding([4, 10])
        .on_press(Message::RightMenu(!open));
    let mut switch = popover(switch)
        .position(popover::Position::Point(Point::new(0.0, 30.0)))
        .on_close(Message::RightMenu(false));
    if open {
        let items = [RightSide::Tiles, RightSide::Favourites, RightSide::Recent].map(|m| {
            button::custom(
                row::with_children(vec![
                    text::body(fl!(side_key(m))).into(),
                    Space::new().width(Length::Fill).into(),
                    if m == side {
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
            .on_press(Message::SetRightSide(m))
            .into()
        });
        switch = switch.popup(
            container(column::with_children(items.into_iter().collect::<Vec<_>>()).spacing(1))
                .padding(6)
                .width(Length::Fixed(170.0))
                .class(menu_card()),
        );
    }
    switch.into()
}

/// Favourites or Recent: four across, icon over name, at most 16.
fn app_grid<'a>(ids: &[String], apps: &'a [App], note: String) -> Element<'a, Message> {
    let found: Vec<(usize, &'a App)> = ids
        .iter()
        .filter_map(|id| apps.iter().enumerate().find(|(_, a)| &a.id == id))
        .take(16)
        .collect();
    let mut col = column::with_capacity(6).spacing(4);
    if found.is_empty() {
        col = col.push(container(text::body(fl!("nothing-yet"))).padding([12, 2]));
    }
    for chunk in found.chunks(4) {
        let mut r = row::with_capacity(4).spacing(4);
        for &(i, app) in chunk {
            let cell = button::custom(
                column::with_children(vec![
                    icon(app.icon.as_cosmic_icon()).size(40).into(),
                    text::caption(&app.name)
                        .wrapping(cosmic::iced::widget::text::Wrapping::None)
                        .into(),
                ])
                .spacing(6)
                .width(Length::Fill)
                .align_x(Alignment::Center),
            )
            .class(quiet_button())
            .padding([10, 4, 8, 4])
            .width(Length::Fill)
            .on_press(Message::Launch(i));
            r = r.push(mouse_area(cell).on_right_press(Message::OpenContext(Target::App(i))));
        }
        for _ in chunk.len()..4 {
            r = r.push(Space::new().width(Length::Fill));
        }
        col = col.push(r);
    }
    col = col.push(container(text::caption(note)).padding([8, 2]));
    thin_scroll(scrollable(container(col).padding([
        0,
        SCROLL_GUTTER,
        12,
        0,
    ])))
    .height(Length::Fill)
    .into()
}

/// Every tile the keyboard can land on, in the order the column draws them:
/// each group's installed tiles, group after group. The first half is the
/// tile each stop refers to; the second is that group's sizes, which
/// `keynav::tile_grid` packs into the cells on screen.
pub fn keyboard_tiles(config: &Config, apps: &[App]) -> (Vec<TileRef>, Vec<Vec<TileSize>>) {
    // Only tiles: the Favourites and Recent grids are their own thing and
    // the keyboard skips the column entirely while one of them is up.
    if config.right_side != RightSide::Tiles {
        return (Vec::new(), Vec::new());
    }
    let installed: HashSet<&str> = apps.iter().map(|a| a.id.as_str()).collect();
    let mut refs = Vec::new();
    let mut groups = Vec::with_capacity(config.groups.len());
    for g in 0..config.groups.len() {
        let visible = config.visible_tiles(g, &installed);
        groups.push(visible.iter().map(|(_, t)| t.size).collect());
        refs.extend(visible.iter().map(|(ti, _)| (g, *ti)));
    }
    (refs, groups)
}

/// `elapsed_for` is called once per tile during view construction to
/// compute each `anim_elapsed`; it is NOT held across the returned
/// Element, so it keeps its own short lifetime and does not have to live
/// as long as the view's `'a` borrows.
pub fn view<'a>(
    v: RightView<'a>,
    elapsed_for: impl Fn(TileRef, crate::tilemotion::Motion) -> std::time::Duration,
) -> Element<'a, Message> {
    let RightView {
        config,
        apps,
        spacing,
        edit,
        favs,
        recent,
        menu_open,
        open_tile_folder,
        context_open,
        renaming,
        focus,
        radius,
        menu_visible,
        hover,
        media,
    } = v;
    let cells = config.tile_cells();
    let width = Length::Fixed(column_width(spacing, cells));
    // Locked, the column keeps its content but loses its controls: no
    // Tiles/Favourites/Recent switch and no Edit toggle. Settings owns them.
    let switch = |grid: Element<'a, Message>| -> Element<'a, Message> {
        let mut col = column::with_capacity(2).spacing(spacing.gap);
        if !config.locked {
            col = col.push(side_switch(config.right_side, menu_open));
        }
        col.push(grid).width(width).into()
    };
    match config.right_side {
        RightSide::Tiles => {}
        RightSide::Favourites => {
            return switch(app_grid(favs, apps, fl!("fav-note")));
        }
        RightSide::Recent => {
            return switch(app_grid(recent, apps, fl!("recent-note")));
        }
    }
    let gap = f32::from(spacing.gap);
    let installed: HashSet<&str> = apps.iter().map(|a| a.id.as_str()).collect();
    let mut groups = column::with_capacity(config.groups.len() * 2).spacing(spacing.gap);
    for (g, group) in config.groups.iter().enumerate() {
        let visible = config.visible_tiles(g, &installed);
        let sizes: Vec<TileSize> = visible.iter().map(|(_, t)| t.size).collect();
        let packed = tile_layout::pack(&sizes, cells);
        let mut layer: Vec<Element<'a, Message>> = Vec::with_capacity(visible.len());
        for ((ti, t), p) in visible.iter().zip(packed.tiles.iter()) {
            let draft = renaming
                .filter(|(rat, _, _)| *rat == (g, *ti))
                .map(|(_, field, s)| (*field, s.as_str()));
            let at_ref = (g, *ti);
            let at = (
                f32::from(p.col) * (CELL + gap),
                f32::from(p.row) * (CELL + gap),
            );
            let dims = (span(p.cols, gap), span(p.rows, gap));
            if let Some(folder_tiles) = t.folder_tiles() {
                let name = t.label.as_deref().unwrap_or("Folder");
                let tile_area = mouse_area(folder_tile(FolderArgs {
                    at: at_ref,
                    name,
                    size: t.size,
                    dims,
                    finish: config.finish,
                    edit,
                    renaming: draft,
                    focus: focus == Some(at_ref),
                    open: open_tile_folder == Some(at_ref),
                    folder_tiles,
                    apps,
                }))
                .on_enter(Message::TileHover(at_ref))
                .on_exit(Message::TileHoverLeave(at_ref));
                layer.push(pin(tile_area).x(at.0).y(at.1).into());
                continue;
            }
            if t.is_media() {
                let tile_area = mouse_area(media_tile(
                    at_ref,
                    dims,
                    config.finish,
                    edit,
                    focus == Some(at_ref),
                    media,
                ))
                .on_enter(Message::TileHover(at_ref))
                .on_exit(Message::TileHoverLeave(at_ref))
                .on_right_press(Message::OpenContext(Target::Tile(at_ref)));
                let tile_el = if edit.on {
                    tile_area.on_press(Message::TilePointerPressed(at_ref))
                } else {
                    tile_area
                };
                layer.push(pin(tile_el).x(at.0).y(at.1).into());
                continue;
            }
            let Some(app_id) = t.app_id() else {
                continue;
            };
            let Some(app) = apps.iter().find(|a| a.id == app_id) else {
                continue;
            };
            let name = t.label.as_deref().unwrap_or(&app.name);
            // Only a picture that is actually there: a moved or deleted
            // file falls back to the finish rather than an empty tile.
            let picture = t
                .image
                .as_deref()
                .filter(|p| std::path::Path::new(p).is_file());
            let is_focus = focus == Some((g, *ti));
            let is_hover = hover == Some((g, *ti));
            let highlighted = is_focus || is_hover;
            // A GIF is decoded once per path+size+radius (gif::load caches),
            // and only if the file is really a GIF — stills skip this and go
            // through tileimage::masked.
            let animation = picture
                .filter(|p| crate::gif::is_gif_file(p))
                .and_then(|p| {
                    crate::gif::load(
                        p,
                        dims.0.round().max(1.0) as u32,
                        dims.1.round().max(1.0) as u32,
                        radius,
                    )
                })
                .filter(|a| a.frames.len() > 1);
            let anim_elapsed = animation
                .as_ref()
                .map(|_| elapsed_for((g, *ti), t.motion))
                .unwrap_or_default();
            let tile_el = mouse_area(tile(TileArgs {
                at: at_ref,
                app,
                name,
                size: t.size,
                dims,
                finish: config.finish,
                color: t
                    .color
                    .as_deref()
                    .filter(|color| *color != THEME_TILE_COLOR)
                    .and_then(parse_hex),
                theme_color: t.color.as_deref() == Some(THEME_TILE_COLOR),
                image: picture,
                brand: config
                    .tile_colors_from_icon
                    .then(|| {
                        app.brand
                            .map(|[r, g, b]| cosmic::iced::Color::from_rgb8(r, g, b))
                    })
                    .flatten(),
                radius,
                from_icon: config.tile_colors_from_icon,
                animation,
                motion: t.motion,
                visible: menu_visible,
                highlighted,
                anim_elapsed,
                icon_over_image: t.icon_over_image,
                show_name: config.show_tile_names,
                edit,
                renaming: draft,
                focus: is_focus,
            }))
            .on_enter(Message::TileHover(at_ref))
            .on_exit(Message::TileHoverLeave(at_ref));
            layer.push(pin(tile_el).x(at.0).y(at.1).into());
        }
        let heading = heading(g, &group.name, spacing, edit);
        groups = groups.push(heading);
        if visible.is_empty() {
            let placeholder: Element<'a, Message> = if edit.on {
                let empty = container(text::caption(fl!("empty-group")))
                    .width(Length::Fixed(grid_width(spacing, cells)))
                    .height(Length::Fixed(span(2, gap)))
                    .center_y(Length::Fill);
                let mut area = mouse_area(empty)
                    .on_right_press(Message::OpenContext(Target::TileBackground(g)))
                    .on_enter(Message::TileGroupHover(g))
                    .on_exit(Message::TileGroupLeave(g));
                if context_open {
                    area = area.on_press(Message::CloseContext);
                }
                area.into()
            } else {
                text::caption(fl!("empty-group")).into()
            };
            groups = groups.push(placeholder);
            continue;
        }
        let grid = container(stack(layer))
            .width(Length::Fixed(grid_width(spacing, cells)))
            .height(Length::Fixed(span(packed.rows.max(1), gap)));
        let grid: Element<'a, Message> = if edit.on {
            let mut area = mouse_area(grid)
                .on_right_press(Message::OpenContext(Target::TileBackground(g)))
                .on_enter(Message::TileGroupHover(g))
                .on_exit(Message::TileGroupLeave(g));
            if context_open {
                area = area.on_press(Message::CloseContext);
            }
            area.into()
        } else {
            grid.into()
        };
        groups = groups.push(grid);
    }
    if edit.on {
        let (label, msg) = if edit.picked.is_some() {
            (fl!("drop-new-group"), Message::DropNew)
        } else {
            (fl!("add-group"), Message::AddGroup)
        };
        groups = groups.push(
            container(
                button::custom(text::body(label))
                    .class(quiet_button())
                    .padding([10, 10])
                    .width(Length::Fill)
                    .on_press(msg),
            )
            .padding([spacing.section, 0, 0, 0]),
        );
    }

    if config.locked {
        return column::with_children(vec![tile_scroll(groups)])
            .width(width)
            .into();
    }

    let toggle = button::custom(text::body(if edit.on {
        fl!("edit-done")
    } else {
        fl!("edit-tiles")
    }))
    .class(if edit.on {
        selected_button()
    } else {
        quiet_button()
    })
    .padding([4, 10])
    .on_press(Message::ToggleEdit);

    let tiles = tile_scroll(groups);
    let tiles = if context_open {
        mouse_area(tiles).on_press(Message::CloseContext).into()
    } else {
        tiles
    };

    column::with_children(vec![
        row::with_children(vec![
            side_switch(config.right_side, menu_open),
            Space::new().width(Length::Fill).into(),
            toggle.into(),
        ])
        .into(),
        tiles,
    ])
    .width(width)
    .into()
}

/// The tile column's scroll view. The grid is padded right by the gutter
/// `column_width` reserved, so the overlay thumb rides beside the tiles
/// instead of over them — the one thing that made the pane read as broken.
fn tile_scroll<'a>(
    groups: cosmic::widget::Column<'a, Message, cosmic::Theme>,
) -> Element<'a, Message> {
    // 12 px of bottom padding so the last heading or tile row never clips
    // against the popup's bottom edge.
    thin_scroll(scrollable(container(groups).padding([
        0,
        SCROLL_GUTTER,
        12,
        0,
    ])))
    .height(Length::Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::{tile_fill, Fill};

    #[test]
    fn a_picture_wins_over_everything() {
        // image > color > auto > finish, whatever else is set.
        assert_eq!(tile_fill(true, true, true, true), Fill::Image);
        assert_eq!(tile_fill(true, false, false, false), Fill::Image);
    }

    #[test]
    fn an_explicit_colour_beats_the_auto_brand() {
        assert_eq!(tile_fill(false, true, true, true), Fill::Explicit);
        assert_eq!(tile_fill(false, true, false, false), Fill::Explicit);
    }

    #[test]
    fn the_brand_colour_fills_a_plain_tile_only_when_turned_on() {
        // On, with a brand: auto. Off: the finish, even with a brand.
        assert_eq!(tile_fill(false, false, true, true), Fill::Auto);
        assert_eq!(tile_fill(false, false, true, false), Fill::Finish);
    }

    #[test]
    fn a_monochrome_icon_falls_back_to_the_finish() {
        // Auto on but the icon yielded no brand colour.
        assert_eq!(tile_fill(false, false, false, true), Fill::Finish);
        assert_eq!(tile_fill(false, false, false, false), Fill::Finish);
    }
}
