#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    ngx_inspector_lib::run();
}
