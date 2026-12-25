//! `atrium-epic-checkout` — Layer 2 modal WebKitGTK Epic Games Store checkout window.

use std::path::{Path, PathBuf};

use anyhow::Result;
use atrium_epic_checkout::{checkout, guard, qr};
use atrium_ipc::InputRoutingMode;
use clap::Parser;

#[derive(Debug, Parser)]
#[command(
    name = "atrium-epic-checkout",
    version,
    about = "Atrium TVOS per-user WebKitGTK Epic Games checkout window"
)]
struct Cli {
    /// Initial Epic Store URL.
    #[arg(long, default_value = "https://store.epicgames.com/en-US/")]
    url: String,

    /// Explicit user home directory for isolated WebKitGTK storage.
    #[arg(long)]
    user_home: Option<PathBuf>,

    /// Force `WEBKIT_DISABLE_DMABUF_RENDERER=1` fallback (retry path on blank frames).
    #[arg(long)]
    disable_dmabuf: bool,

    /// Emit deterministic JSON summary (guards, isolated path, QR SVG length, purchase detection) without opening GTK.
    #[arg(long)]
    dry_run: bool,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    let vendor = guard::probe_vendor(Path::new("/sys/class/drm"));
    let guards = guard::env_guards_for_gpu(vendor, cli.disable_dmabuf);

    // Apply NVIDIA Wayland / DMABUF guards strictly BEFORE WebKitGTK initializes.
    for (k, v) in &guards {
        // SAFETY: Executed at startup on the single main thread before GTK/WebKit threads spawn.
        unsafe { std::env::set_var(k, v) };
    }

    let home = cli
        .user_home
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let data_dir = guard::epic_webview_data_dir(&home);
    let qr_svg = qr::render_phone_qr_svg(&cli.url, 140).map_err(|e| anyhow::anyhow!(e))?;

    if cli.dry_run {
        let summary = serde_json::json!({
            "gpu_vendor": vendor,
            "env_guards": guards,
            "data_dir": data_dir,
            "url": cli.url,
            "qr_svg_bytes": qr_svg.len(),
            "purchase_event": checkout::purchase_event_for_url(&cli.url),
            "routing_mode": InputRoutingMode::MouseCaptcha,
        });
        println!("{}", serde_json::to_string_pretty(&summary)?);
        return Ok(());
    }

    #[cfg(feature = "gtk-webview")]
    {
        run_gtk_window(&cli.url, &data_dir)
    }

    #[cfg(not(feature = "gtk-webview"))]
    {
        let _ = data_dir;
        anyhow::bail!("built without gtk-webview feature; rebuild with --features gtk-webview")
    }
}

#[cfg(feature = "gtk-webview")]
fn run_gtk_window(url: &str, data_dir: &Path) -> Result<()> {
    use gtk::prelude::*;
    use webkit2gtk::{LoadEvent, WebContext, WebView, WebViewExt, WebsiteDataManager};

    gtk::init().map_err(|e| anyhow::anyhow!("GTK init failed: {e}"))?;
    let _ = std::fs::create_dir_all(data_dir);

    let data_str = data_dir.to_string_lossy().to_string();
    let mgr = WebsiteDataManager::builder()
        .base_data_directory(&data_str)
        .base_cache_directory(&data_str)
        .build();
    let context = WebContext::with_website_data_manager(&mgr);

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    // Title matches `PlaneManager::classify_plane` -> Layer 2 (`Modal`).
    window.set_title("Epic Games Checkout");
    window.set_default_size(1280, 760);

    let root_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    header.set_margin_start(16);
    header.set_margin_end(16);
    header.set_margin_top(10);
    header.set_margin_bottom(10);

    let title_label = gtk::Label::new(Some("Epic Games Checkout · Stick-to-Mouse Active"));
    let qr_button = gtk::Button::with_label("Finish on Phone (QR)");
    header.pack_start(&title_label, false, false, 0);
    header.pack_end(&qr_button, false, false, 0);

    let webview = WebView::with_context(&context);
    webview.load_uri(url);

    let qr_win_url = url.to_string();
    let parent_ref = window.clone();
    qr_button.connect_clicked(move |_| {
        let dialog = gtk::MessageDialog::new(
            Some(&parent_ref),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Info,
            gtk::ButtonsType::Close,
            &format!("Open this checkout URL on your phone:\n\n{qr_win_url}"),
        );
        dialog.run();
        dialog.close();
    });

    // PayPal / 3DS popup modal handling (`create` signal).
    let popup_parent = window.clone();
    webview.connect_create(move |_, _| {
        let popup = gtk::Window::new(gtk::WindowType::Toplevel);
        popup.set_title("Epic Games Checkout — Verification");
        popup.set_transient_for(Some(&popup_parent));
        popup.set_modal(true);
        popup.set_default_size(520, 680);
        let child = WebView::new();
        popup.add(&child);
        popup.show_all();
        Some(child.upcast())
    });

    // Post-purchase URL hook triggering Epic library sync toast.
    webview.connect_load_changed(|wv, event| {
        if event == LoadEvent::Committed
            && let Some(uri) = wv.uri()
            && let Some(ev) = checkout::purchase_event_for_url(uri.as_str())
        {
            tracing::info!(url = %ev.url, toast = %ev.toast_message, "Epic purchase detected");
        }
    });

    root_box.pack_start(&header, false, false, 0);
    root_box.pack_start(&webview, true, true, 0);
    window.add(&root_box);
    window.connect_delete_event(|_, _| {
        gtk::main_quit();
        gtk::glib::Propagation::Proceed
    });

    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        rt.block_on(checkout::set_input_routing(InputRoutingMode::MouseCaptcha));
    }

    window.show_all();
    gtk::main();

    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        rt.block_on(checkout::set_input_routing(InputRoutingMode::Shell));
    }
    Ok(())
}
