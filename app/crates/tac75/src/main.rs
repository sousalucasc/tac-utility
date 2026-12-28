#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod drawing;
mod firmware;
mod icons;
mod keyboard;
mod lang;
mod light;
mod motion;
mod pairs;
mod profiles;
mod remap;
mod screens;
mod studio;
mod switches;
#[cfg(test)]
mod tests;
mod theme;
mod widgets;

use std::borrow::Cow;

use gpui::{prelude::*, px, size, App, Bounds, TitlebarOptions, WindowBounds, WindowOptions};
use studio::Studio;

const FONTS: [&[u8]; 3] = [
    include_bytes!("../../../assets/fonts/NunitoSans-Regular.ttf"),
    include_bytes!("../../../assets/fonts/NunitoSans-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/NunitoSans-Bold.ttf"),
];

fn main() {
    #[cfg(not(feature = "captura"))]
    {
        device::backup::move_old_dir();
        lang::start(device::backup::app_dir().join("idioma.txt"));
    }
    // As capturas não dependem do que está escolhido neste computador.
    #[cfg(feature = "captura")]
    if let Some(lang) = std::env::var("TAC75_IDIOMA").ok().and_then(|code| lang::Lang::from_code(&code)) {
        lang::choose(lang);
    }
    gpui_platform::application().run(|cx: &mut App| {
        let fonts = FONTS.iter().map(|font| Cow::Borrowed(*font)).collect();
        if let Err(error) = cx.text_system().add_fonts(fonts) {
            eprintln!("fonte não carregada: {error:#}");
        }
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.), px(900.)), cx))),
            window_min_size: Some(size(px(1360.), px(760.))),
            titlebar: Some(TitlebarOptions { title: Some(theme::APP_NAME.into()), ..Default::default() }),
            // As capturas não aparecem nem tiram o foco de quem está usando o PC.
            show: !cfg!(feature = "captura"),
            focus: !cfg!(feature = "captura"),
            ..Default::default()
        };
        let opening = cx.open_window(options, |window, cx| cx.new(|cx| Studio::new(window, cx)));
        cx.spawn(async move |cx| match opening.await {
            #[cfg(feature = "captura")]
            Ok(window) => studio::capture(window, cx).await,
            #[cfg(not(feature = "captura"))]
            Ok(window) => {
                // `--demo` abre sem procurar o teclado.
                if !std::env::args().any(|arg| arg == "--demo") {
                    let _ =
                        window.update(cx, |studio, _, cx| studio.connect(device::spawn(device::Usb::default()), cx));
                }
            }
            Err(error) => {
                eprintln!("não foi possível abrir a janela: {error:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        if !cfg!(feature = "captura") {
            cx.activate(true);
        }
    });
}
