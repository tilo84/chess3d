use chess3d::app::App;
use clap::Parser;

#[derive(Parser)]
#[command(name = "chess3d", about = "3D-Schach mit OpenGL")]
struct Cli {
    /// Screenshot-Modus: rendert ein Frame und speichert PNG
    #[arg(long, value_name = "PFAD")]
    screenshot: Option<String>,
    /// Szenario fuer den Screenshot-Modus: start | midgame | mate | menu
    #[arg(long, default_value = "start", value_name = "SZENARIO")]
    scenario: String,
    /// Direkt dem Host an dieser Adresse beitreten (ip:port)
    #[arg(long, value_name = "ADRESSE")]
    join: Option<String>,
}

fn main() {
    let cli = Cli::parse();
    let mut app = App::new();
    if let Some(addr) = &cli.join {
        if let Err(e) = app.start_join(addr.clone(), "Spieler") {
            eprintln!("Beitritt fehlgeschlagen: {e}");
            std::process::exit(1);
        }
    }
    let screenshot = cli.screenshot.map(|p| (cli.scenario.clone(), p));
    if let Err(e) = chess3d::app_ui::run(app, screenshot) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}