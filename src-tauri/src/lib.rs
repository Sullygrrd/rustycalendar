// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/

mod caldav;

use serde::Serialize;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Argument ajouté quand Windows lance l'app à l'ouverture de session :
/// dans ce cas la fenêtre principale reste cachée et seuls les widgets s'affichent.
const AUTOSTART_FLAG: &str = "--autostart";

/// Préfixe des étiquettes de fenêtres widget (voir capabilities/default.json).
const WIDGET_PREFIX: &str = "widget-";

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

/// Commande pour initialiser l'application (future usage)
#[tauri::command]
fn init_app() -> Result<(), String> {
    Ok(())
}

/// Taille (largeur, hauteur) en pixels logiques de chaque type de widget.
fn widget_size(kind: &str) -> Option<(f64, f64)> {
    match kind {
        "today-s" => Some((170.0, 170.0)),
        "today-m" | "tasks" => Some((360.0, 170.0)),
        "month" => Some((360.0, 380.0)),
        "events" => Some((360.0, 190.0)),
        _ => None,
    }
}

/// Tailles mini et maxi d'un widget qu'on étire (phase 4), en pixels logiques.
fn widget_limits(kind: &str) -> Option<((f64, f64), (f64, f64))> {
    match kind {
        "today-s" | "today-m" => Some(((150.0, 150.0), (520.0, 520.0))),
        "month" => Some(((300.0, 330.0), (600.0, 640.0))),
        "tasks" => Some(((220.0, 150.0), (520.0, 640.0))),
        "events" => Some(((220.0, 120.0), (520.0, 640.0))),
        _ => None,
    }
}

fn has_widgets(app: &AppHandle) -> bool {
    app.webview_windows()
        .keys()
        .any(|label| label.starts_with(WIDGET_PREFIX))
}

fn show_main_window(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
    }
}

/// Ouvre (ou montre, s'il existe déjà) le widget `id` sur le bureau.
/// Le front retrouve le type du widget grâce à l'étiquette `widget-<id>`.
/// Commande asynchrone : sous Windows, créer une fenêtre depuis une commande synchrone peut bloquer l'app.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn open_widget(
    app: AppHandle,
    id: String,
    kind: String,
    x: f64,
    y: f64,
    width: Option<f64>,
    height: Option<f64>,
) -> Result<(), String> {
    let valid_id = !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !valid_id {
        return Err(format!("Identifiant de widget invalide : {id}"));
    }
    let (default_w, default_h) =
        widget_size(&kind).ok_or_else(|| format!("Type de widget inconnu : {kind}"))?;
    let ((min_w, min_h), (max_w, max_h)) = widget_limits(&kind).unwrap_or(((150.0, 150.0), (640.0, 640.0)));
    // Taille enregistrée par l'utilisateur, ramenée entre les bornes du widget.
    let width = width.unwrap_or(default_w).clamp(min_w, max_w);
    let height = height.unwrap_or(default_h).clamp(min_h, max_h);

    let label = format!("{WIDGET_PREFIX}{id}");
    if let Some(existing) = app.get_webview_window(&label) {
        existing.show().map_err(|e| e.to_string())?;
        return Ok(());
    }

    WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
        .title("Widget RustyCalendar")
        .inner_size(width, height)
        .min_inner_size(min_w, min_h)
        .max_inner_size(max_w, max_h)
        .position(x, y)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        // Étirable seulement pendant un geste sur un bord (voir DesktopWidget.vue) : un widget
        // étirable en permanence serait agrandi par l'ancrage de Windows quand on le pose sur un bord.
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .always_on_bottom(true)
        .focused(false)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Clone, Serialize)]
struct NavigatePayload {
    view: Option<String>,
    date: Option<String>,
    entry: Option<String>,
    /// show (par défaut), new-event, new-task, edit, delete
    action: Option<String>,
}

/// Montre la fenêtre principale et, si demandé, l'amène sur une vue, une date ou une fiche.
#[tauri::command]
fn show_main(
    app: AppHandle,
    view: Option<String>,
    date: Option<String>,
    entry: Option<String>,
    action: Option<String>,
) -> Result<(), String> {
    let action = action.filter(|a| ["show", "new-event", "new-task", "edit", "delete"].contains(&a.as_str()));
    show_main_window(&app);
    app.emit_to("main", "navigate", NavigatePayload { view, date, entry, action })
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    // En développement (`npm run tauri dev`), on n'inscrit pas l'exécutable de debug au démarrage :
    // il chargerait le serveur Vite, absent à l'ouverture de session. À tester avec `npm run tauri build`.
    if cfg!(debug_assertions) && enabled {
        return Ok(());
    }
    let launcher = app.autolaunch();
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result.map_err(|e| e.to_string())
}

#[tauri::command]
fn is_autostart_enabled(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

/// Icône de la zone de notification : rouvre l'app quand seuls les widgets sont visibles.
fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Ouvrir RustyCalendar", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;

    let mut tray = TrayIconBuilder::with_id("main-tray")
        .tooltip("RustyCalendar")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(caldav::CalDavState::new())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_FLAG]),
        ))
        // Mises à jour automatiques depuis les Releases GitHub.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            build_tray(app.handle())?;
            // La fenêtre principale est créée cachée (tauri.conf.json) :
            // on la montre sauf si Windows a lancé l'app à l'ouverture de session.
            let launched_at_login = std::env::args().any(|arg| arg == AUTOSTART_FLAG);
            if !launched_at_login {
                show_main_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Fermer la fenêtre principale alors que des widgets sont posés : on la cache,
            // l'app reste dans la zone de notification. Sans widget, elle se ferme normalement.
            if window.label() == "main"
                && let WindowEvent::CloseRequested { api, .. } = event
                    && has_widgets(window.app_handle()) {
                        api.prevent_close();
                        let _ = window.hide();
                    }
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            init_app,
            open_widget,
            show_main,
            set_autostart,
            is_autostart_enabled,
            caldav::caldav_discover,
            caldav::caldav_save_password,
            caldav::caldav_forget_account,
            caldav::caldav_sync,
            caldav::caldav_save_item,
            caldav::caldav_delete_item
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
