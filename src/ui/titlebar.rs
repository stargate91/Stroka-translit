//! Custom window titlebar chrome and geometrically anchored header dropdown popovers.

use iced::widget::{button, container, mouse_area, row, space, svg, text, Column};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Font, Length, Padding, Shadow, Vector,
};

use crate::i18n::{dict, LocaleCode, SUPPORTED_LOCALES};
use crate::prefs::ThemeMode;
use crate::theme::ThemePalette;
use crate::ui::styles::{
    flag_handle, logo_handle, tinted_icon, to_color, win_icon_button, ChromeIcon, ICON_BUTTON_SIZE,
};
use crate::ui::{ActiveOverlay, Message, ViewModel};

const TITLEBAR_HEIGHT: f32 = 41.0;
const TITLEBAR_PAD_H: f32 = 10.0;
const CONTROLS_SPACING: f32 = 4.0;
const DIVIDER_WIDTH: f32 = 1.0;
const DROPDOWN_TOP_OFFSET: f32 = TITLEBAR_HEIGHT + 3.0;
// Right offsets computed from right-hand titlebar controls so popovers stay aligned beneath their triggers:
// [Lang] [Theme] [AppMenu] | [Pin] [Min] [Max] [Close]
const APP_MENU_RIGHT_OFFSET: f32 =
    TITLEBAR_PAD_H + 4.0 * (ICON_BUTTON_SIZE + CONTROLS_SPACING) + DIVIDER_WIDTH + CONTROLS_SPACING;
const LANG_MENU_RIGHT_OFFSET: f32 =
    APP_MENU_RIGHT_OFFSET + 2.0 * (ICON_BUTTON_SIZE + CONTROLS_SPACING);

fn build_menu_trigger<'a>(
    open: bool,
    hotkey_active: bool,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let bg_accent_soft = to_color(pal.bg_accent_soft);
    let bg_danger = to_color(pal.bg_danger_soft);
    let border_accent = to_color(pal.border_accent);
    let border_danger = to_color(pal.border_danger);
    let text_primary = to_color(pal.text_primary);
    let text_accent = to_color(pal.text_accent);
    let text_danger = to_color(pal.text_danger);

    let tint = if !hotkey_active {
        text_danger
    } else if open {
        text_accent
    } else {
        text_primary
    };

    button(
        container(tinted_icon(ChromeIcon::Menu, 12.0, tint))
            .width(Length::Fixed(ICON_BUTTON_SIZE))
            .height(Length::Fixed(ICON_BUTTON_SIZE))
            .center_x(Length::Fixed(ICON_BUTTON_SIZE))
            .center_y(Length::Fixed(ICON_BUTTON_SIZE)),
    )
    .padding(0)
    .on_press(Message::ToggleAppMenu)
    .style(move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, border_col) = if open {
            (bg_accent_soft, border_accent)
        } else if !hotkey_active {
            (bg_danger, border_danger)
        } else if hovered {
            (bg_surface_2, Color::TRANSPARENT)
        } else {
            (Color::TRANSPARENT, Color::TRANSPARENT)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: tint,
            border: Border {
                color: border_col,
                width: 1.0,
                radius: 5.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    })
    .into()
}

fn build_lang_trigger<'a>(
    locale: LocaleCode,
    open: bool,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let text_primary = to_color(pal.text_primary);

    button(
        row![
            svg(flag_handle(locale))
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(11.0)),
            text(locale.code().to_ascii_uppercase())
                .size(11)
                .color(text_primary),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .on_press(Message::ToggleLangMenu)
    .style(move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if open || hovered {
                bg_surface_2
            } else {
                Color::TRANSPARENT
            })),
            text_color: text_primary,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 5.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    })
    .into()
}

/// Builds the custom draggable window titlebar with locale/theme/menu and window buttons.
pub fn build_titlebar<'a>(vm: &ViewModel<'a>) -> Element<'a, Message> {
    let pal = vm.palette;
    let strings = dict(vm.prefs.locale);

    let bg_surface = to_color(pal.bg_surface);
    let border_subtle = to_color(pal.border_subtle);
    let text_primary = to_color(pal.text_primary);
    let text_muted = to_color(pal.text_muted);

    let mut drag_brand = mouse_area(
        container(
            row![
                svg(logo_handle())
                    .width(Length::Fixed(18.0))
                    .height(Length::Fixed(18.0)),
                text(&strings.app.name).size(13).color(text_primary),
                text(format!("· {}", strings.app.subtitle))
                    .size(13)
                    .color(text_muted),
                space::horizontal().width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .padding([0, 4]),
        )
        .width(Fill)
        .height(Fill)
        .align_y(Alignment::Center),
    )
    .on_press(Message::TitlebarPressed)
    .on_release(Message::TitlebarReleased)
    .on_double_click(Message::ToggleMaximize);
    if vm.titlebar_pressed {
        drag_brand = drag_brand.on_move(Message::TitlebarMoved);
    }

    let theme_icon = match vm.prefs.theme {
        ThemeMode::Light => ChromeIcon::Moon,
        ThemeMode::Dark => ChromeIcon::Sun,
    };
    let max_icon = if vm.maximized {
        ChromeIcon::Restore
    } else {
        ChromeIcon::Maximize
    };

    let divider = container(
        space()
            .width(Length::Fixed(DIVIDER_WIDTH))
            .height(Length::Fixed(14.0)),
    )
    .style(move |_theme| container::Style {
        background: Some(Background::Color(border_subtle)),
        ..container::Style::default()
    });

    let controls = row![
        build_lang_trigger(
            vm.prefs.locale,
            vm.overlay == ActiveOverlay::LanguageMenu,
            pal,
        ),
        win_icon_button(theme_icon, false, false, Message::ToggleTheme, pal),
        build_menu_trigger(vm.overlay == ActiveOverlay::AppMenu, vm.hotkey_active, pal),
        divider,
        win_icon_button(
            ChromeIcon::Pin,
            vm.prefs.always_on_top,
            false,
            Message::ToggleAlwaysOnTop,
            pal,
        ),
        win_icon_button(
            ChromeIcon::Minimize,
            false,
            false,
            Message::MinimizeWindow,
            pal,
        ),
        win_icon_button(max_icon, false, false, Message::ToggleMaximize, pal),
        win_icon_button(ChromeIcon::Close, false, true, Message::HideWindow, pal),
    ]
    .spacing(CONTROLS_SPACING)
    .align_y(Alignment::Center);

    iced::widget::column![
        container(
            row![drag_brand, controls]
                .spacing(8)
                .align_y(Alignment::Center),
        )
        .width(Fill)
        .height(Length::Fixed(TITLEBAR_HEIGHT))
        .align_y(Alignment::Center)
        .padding(Padding::from([0.0, TITLEBAR_PAD_H]))
        .style(move |_theme| container::Style {
            background: Some(Background::Color(bg_surface)),
            ..container::Style::default()
        }),
        container(space().width(Fill).height(Length::Fixed(1.0))).style(move |_theme| {
            container::Style {
                background: Some(Background::Color(border_subtle)),
                ..container::Style::default()
            }
        }),
    ]
    .into()
}

fn anchored_dropdown<'a>(
    content: impl Into<Element<'a, Message>>,
    width: f32,
    right_offset: f32,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let bg_popover = to_color(pal.bg_popover);
    let border_strong = to_color(pal.border_strong);

    let card = mouse_area(
        container(content)
            .width(Length::Fixed(width))
            .padding(4)
            .style(move |_theme| container::Style {
                background: Some(Background::Color(bg_popover)),
                border: Border {
                    color: border_strong,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba8(0, 0, 0, 0.42),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 10.0,
                },
                ..container::Style::default()
            }),
    )
    .on_press(Message::Noop);

    mouse_area(
        container(card)
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::Start)
            .padding(Padding {
                top: DROPDOWN_TOP_OFFSET,
                right: right_offset,
                bottom: 0.0,
                left: 0.0,
            }),
    )
    .on_press(Message::CloseOverlays)
    .into()
}

/// Builds the titlebar-anchored language selector dropdown popover.
pub fn build_lang_menu_overlay<'a>(
    active_locale: LocaleCode,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let text_primary = to_color(pal.text_primary);
    let text_muted = to_color(pal.text_muted);
    let text_accent = to_color(pal.text_accent);

    let mut list = Column::new().spacing(2);
    for locale in SUPPORTED_LOCALES {
        let is_active = locale == active_locale;
        list = list.push(
            button(
                row![
                    svg(flag_handle(locale))
                        .width(Length::Fixed(16.0))
                        .height(Length::Fixed(11.0)),
                    text(locale.native_label()).size(12).color(if is_active {
                        text_primary
                    } else {
                        text_muted
                    }),
                    space::horizontal().width(Fill),
                    text(if is_active { "✓" } else { "" })
                        .size(11)
                        .color(text_accent),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([6, 8])
            .on_press(Message::SelectLocale(locale))
            .style(move |_theme, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(if is_active || hovered {
                        bg_surface_2
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: text_primary,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 4.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            }),
        );
    }

    anchored_dropdown(list, 132.0, LANG_MENU_RIGHT_OFFSET, pal)
}

/// Builds the titlebar-anchored application menu dropdown (`Autostart`, `Keybindings`, `About`).
pub fn build_app_menu_overlay<'a>(
    locale: LocaleCode,
    autostart_enabled: bool,
    hotkey_active: bool,
    open_keybindings_hint: String,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let strings = dict(locale);
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let text_primary = to_color(pal.text_primary);
    let text_muted = to_color(pal.text_muted);
    let text_accent = to_color(pal.text_accent);
    let text_danger = to_color(pal.text_danger);

    let menu_item = |label: &'a str,
                     hint: String,
                     warn: bool,
                     accent_hint: bool,
                     msg: Message|
     -> Element<'a, Message> {
        let hint_color = if warn {
            text_danger
        } else if accent_hint {
            text_accent
        } else {
            text_muted
        };
        button(
            row![
                text(label)
                    .size(12)
                    .color(if warn { text_danger } else { text_primary }),
                space::horizontal().width(Fill),
                text(hint).size(11).color(hint_color).font(Font::MONOSPACE),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding([7, 10])
        .on_press(msg)
        .style(move |_theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hovered {
                    bg_surface_2
                } else {
                    Color::TRANSPARENT
                })),
                text_color: text_primary,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 4.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
    };

    let autostart_hint = if autostart_enabled {
        "✓".to_owned()
    } else {
        String::new()
    };
    let keybindings_hint = if hotkey_active {
        open_keybindings_hint
    } else {
        "!".to_owned()
    };
    let list = Column::new()
        .spacing(2)
        .push(menu_item(
            &strings.menu.autostart,
            autostart_hint,
            false,
            autostart_enabled,
            Message::ToggleAutostart,
        ))
        .push(menu_item(
            &strings.menu.keybindings,
            keybindings_hint,
            !hotkey_active,
            false,
            Message::OpenKeybindings,
        ))
        .push(menu_item(
            &strings.menu.about,
            String::new(),
            false,
            false,
            Message::OpenAbout,
        ));

    anchored_dropdown(list, 212.0, APP_MENU_RIGHT_OFFSET, pal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropdown_offsets_match_titlebar_control_geometry() {
        assert!((APP_MENU_RIGHT_OFFSET - 127.0).abs() < f32::EPSILON);
        assert!((LANG_MENU_RIGHT_OFFSET - 183.0).abs() < f32::EPSILON);
        const {
            assert!(LANG_MENU_RIGHT_OFFSET > APP_MENU_RIGHT_OFFSET);
        }
    }
}
