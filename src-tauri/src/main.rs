// No extra console window for the windowed app on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // The same executable runs the AI model in a separate process (ai/worker.rs).
    if args.get(1).map(String::as_str) == Some("--ai-worker") {
        ut_app::ai::worker::main();
        return;
    }
    if ut_app::cli::wanted(&args) {
        std::process::exit(ut_app::cli::main(args));
    }
    ut_app::run();
}
