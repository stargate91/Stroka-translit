//! Centered modal overlay dialogs (`Shortcuts` and `About`).

use iced::widget::{button, container, mouse_area, row, space, svg, text, Column};
use iced::{Alignment, Background, Border, Color, Element, Fill, Font, Length, Shadow, Vector};

use crate::i18n::{dict, format_hotkey_template, LocaleCode};
use crate::keybindings::{KeybindingsConfig, ShortcutAction, ALL_SHORTCUT_ACTIONS};
use crate::prefs::config_dir;
use crate::theme::ThemePalette;
use crate::ui::styles::{logo_handle, subtle_button, to_color, win_icon_button, ChromeIcon};
use crate::ui::Message;

fn centered_modal_backdrop<'a>(
    body: impl Into<Element<'a, Message>>,
    width: f32,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let bg_popover = to_color(pal.bg_popover);
    let border_strong = to_color(pal.border_strong);

    // Intercept clicks inside the modal card so backdrop clicks outside close cleanly without leaking through.
    let card = mouse_area(
        container(body)
            .width(Length::Fixed(width))
            .padding(18)
            .style(move |_theme| container::Style {
                background: Some(Background::Color(bg_popover)),
                border: Border {
                    color: border_strong,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba8(0, 0, 0, 0.5),
                    offset: Vector::new(0.0, 6.0),
                    blur_radius: 14.0,
                },
                ..container::Style::default()
            }),
    )
    .on_press(Message::Noop);

    mouse_area(
        container(card)
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill)
            .style(|_theme| container::Style {
                background: Some(Background::Color(Color::from_rgba8(0, 0, 0, 0.55))),
                ..container::Style::default()
            }),
    )
    .on_press(Message::CloseOverlays)
    .into()
}

fn build_shortcut_row<'a>(
    action: ShortcutAction,
    desc: &'a str,
    keys_label: String,
    recording: bool,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let bg_hover = to_color(pal.bg_hover);
    let bg_accent_soft = to_color(pal.bg_accent_soft);
    let border_subtle = to_color(pal.border_subtle);
    let border_strong = to_color(pal.border_strong);
    let border_accent = to_color(pal.border_accent);
    let text_primary = to_color(pal.text_primary);
    let text_accent = to_color(pal.text_accent);
    let text_muted = to_color(pal.text_muted);

    let msg = if recording {
        Message::CancelRebindShortcut
    } else {
        Message::StartRebindShortcut(action)
    };

    let chip = button(
        text(keys_label)
            .size(11)
            .color(if recording { text_accent } else { text_primary })
            .font(Font::MONOSPACE),
    )
    .padding([3, 8])
    .on_press(msg)
    .style(move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, bcol, fg) = if recording {
            (bg_accent_soft, border_accent, text_accent)
        } else if hovered {
            (bg_hover, border_strong, text_primary)
        } else {
            (bg_surface_2, border_subtle, text_primary)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: bcol,
                width: 1.0,
                radius: 4.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    });

    row![
        text(desc).size(13).color(text_muted),
        space::horizontal().width(Fill),
        chip,
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

/// Builds the interactive Keybindings customization modal overlay.
pub fn build_shortcuts_modal_overlay<'a>(
    locale: LocaleCode,
    bindings: &KeybindingsConfig,
    recording: Option<ShortcutAction>,
    hotkey_active: bool,
    binding_error: Option<&'a str>,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let strings = dict(locale);

    let bg_danger = to_color(pal.bg_danger_soft);
    let border_danger = to_color(pal.border_danger);
    let text_primary = to_color(pal.text_primary);
    let text_muted = to_color(pal.text_muted);
    let text_danger = to_color(pal.text_danger);

    let header = row![
        text(&strings.shortcuts.title).size(14).color(text_primary),
        space::horizontal().width(Fill),
        win_icon_button(ChromeIcon::Close, false, false, Message::CloseOverlays, pal),
    ]
    .align_y(Alignment::Center);

    let mut body = Column::new().spacing(10).push(header);

    let warning_msg = binding_error.map(str::to_owned).or_else(|| {
        (!hotkey_active).then(|| {
            format_hotkey_template(
                &strings.app.hotkey_unavailable,
                &bindings.global_toggle.format(),
            )
        })
    });

    if let Some(err_text) = warning_msg {
        body = body.push(
            container(
                text(err_text)
                    .size(12)
                    .color(text_danger)
                    .wrapping(iced::widget::text::Wrapping::Word),
            )
            .width(Fill)
            .padding([6, 10])
            .style(move |_theme| container::Style {
                background: Some(Background::Color(bg_danger)),
                border: Border {
                    color: border_danger,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..container::Style::default()
            }),
        );
    }

    for action in ALL_SHORTCUT_ACTIONS {
        let desc = match action {
            ShortcutAction::GlobalToggle => strings.shortcuts.global_toggle.as_str(),
            ShortcutAction::SwitchMode => strings.shortcuts.switch_mode.as_str(),
            ShortcutAction::CopyAndHide => strings.shortcuts.copy_hide.as_str(),
            ShortcutAction::HideWindow => strings.shortcuts.hide_window.as_str(),
            ShortcutAction::OpenKeybindings => strings.shortcuts.open_keybindings.as_str(),
        };
        let is_recording = recording == Some(action);
        let label = if is_recording {
            strings.shortcuts.recording.clone()
        } else {
            bindings.get(action).format()
        };
        body = body.push(build_shortcut_row(action, desc, label, is_recording, pal));
    }

    let can_reset = *bindings != KeybindingsConfig::default();
    let footer = row![
        text(&strings.shortcuts.hint).size(11).color(text_muted),
        space::horizontal().width(Fill),
        subtle_button(
            &strings.shortcuts.reset,
            false,
            can_reset.then_some(Message::ResetKeybindings),
            pal,
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    body = body.push(footer);

    centered_modal_backdrop(body, 384.0, pal)
}

fn build_about_info_card<'a>(locale: LocaleCode, pal: &ThemePalette) -> Element<'a, Message> {
    let strings = dict(locale);
    let bg_surface = to_color(pal.bg_surface);
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let border_subtle = to_color(pal.border_subtle);
    let text_primary = to_color(pal.text_primary);
    let text_muted = to_color(pal.text_muted);

    let meta_row = |label: &'a str, value: String, mono: bool| -> Element<'a, Message> {
        let val_text = if mono {
            text(value)
                .size(11)
                .color(text_primary)
                .font(Font::MONOSPACE)
        } else {
            text(value).size(12).color(text_primary)
        };
        row![
            text(label).size(12).color(text_muted),
            space::horizontal().width(Fill),
            val_text,
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
    };

    let theme_path = config_dir().map_or_else(
        || "stroka/theme.css".to_owned(),
        |d| d.join("theme.css").display().to_string(),
    );

    let theme_path_block = Column::new()
        .spacing(4)
        .width(Fill)
        .push(text(&strings.about.config_label).size(12).color(text_muted))
        .push(
            container(
                text(theme_path)
                    .size(11)
                    .color(text_primary)
                    .font(Font::MONOSPACE)
                    .width(Fill)
                    .wrapping(text::Wrapping::WordOrGlyph),
            )
            .width(Fill)
            .padding([5, 8])
            .style(move |_theme| container::Style {
                background: Some(Background::Color(bg_surface)),
                border: Border {
                    color: border_subtle,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..container::Style::default()
            }),
        );

    container(
        Column::new()
            .spacing(6)
            .width(Fill)
            .push(meta_row(
                &strings.about.version_label,
                format!("v{}", env!("CARGO_PKG_VERSION")),
                true,
            ))
            .push(meta_row(
                &strings.about.stack_label,
                strings.about.stack_value.clone(),
                false,
            ))
            .push(meta_row(
                &strings.about.license_label,
                env!("CARGO_PKG_LICENSE").to_owned(),
                false,
            ))
            .push(theme_path_block),
    )
    .width(Fill)
    .padding(10)
    .style(move |_theme| container::Style {
        background: Some(Background::Color(bg_surface_2)),
        border: Border {
            color: border_subtle,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

/// Builds the centered About Stroka modal overlay.
pub fn build_about_modal_overlay<'a>(
    locale: LocaleCode,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let strings = dict(locale);
    let text_primary = to_color(pal.text_primary);
    let text_muted = to_color(pal.text_muted);

    let header = row![
        text(&strings.about.title).size(14).color(text_primary),
        space::horizontal().width(Fill),
        win_icon_button(ChromeIcon::Close, false, false, Message::CloseOverlays, pal),
    ]
    .align_y(Alignment::Center);

    let identity = row![
        svg(logo_handle())
            .width(Length::Fixed(32.0))
            .height(Length::Fixed(32.0)),
        Column::new()
            .spacing(2)
            .push(
                row![
                    text(&strings.app.name).size(15).color(text_primary),
                    text(format!("· {}", strings.app.subtitle))
                        .size(14)
                        .color(text_muted),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .push(
                text(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .size(12)
                    .color(text_muted)
                    .font(Font::MONOSPACE),
            ),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let body = Column::new()
        .spacing(12)
        .push(header)
        .push(identity)
        .push(text(&strings.about.description).size(12).color(text_muted))
        .push(build_about_info_card(locale, pal));

    centered_modal_backdrop(body, 392.0, pal)
}
