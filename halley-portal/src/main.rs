mod auth;
mod compositor;
mod pipewire;
mod screencast;
mod screenshot;
mod session;

use zbus::blocking::Connection;

const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.halley";
const OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "-h" | "--help"))
    {
        print_help();
        return;
    }
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "-V" | "--version"))
    {
        println!("xdg-desktop-portal-halley {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if !args.is_empty() {
        eprintln!("xdg-desktop-portal-halley: unknown argument {:?}", args[0]);
        std::process::exit(2);
    }

    // The journal adds the time.
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(false)
        .with_ansi(false)
        .without_time()
        .init();
    if let Err(err) = run() {
        tracing::error!("portal failed: {err}");
        std::process::exit(1);
    }
}

fn print_help() {
    println!("xdg-desktop-portal-halley {}", env!("CARGO_PKG_VERSION"));
    println!();
    println!("Halley ScreenCast and Screenshot portal backend.");
    println!("Normally started by xdg-desktop-portal through D-Bus activation.");
    println!();
    println!("Options:");
    println!("  -h, --help     Show this help");
    println!("  -V, --version  Show the version");
}

fn run() -> zbus::Result<()> {
    let connection = Connection::session()?;
    let producer = std::sync::Arc::new(pipewire::Producer::new());
    connection.object_server().at(
        OBJECT_PATH,
        screencast::ScreenCastInterface::new(connection.clone(), producer),
    )?;
    connection.object_server().at(
        OBJECT_PATH,
        screenshot::ScreenshotInterface::new(connection.clone()),
    )?;
    connection.request_name(BUS_NAME)?;
    tracing::info!("portal ready: bus={BUS_NAME} object={OBJECT_PATH}");

    loop {
        std::thread::park();
    }
}
