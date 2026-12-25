#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `potluck mcp` serves meetings to an AI assistant instead of opening the app.
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        return potluck_lib::mcp::serve();
    }
    potluck_lib::run()
}
