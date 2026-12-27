//! Gives the panel the name and icon that Windows shows in Task Manager.

fn main() {
    println!("cargo:rerun-if-changed=../installer/klybbi.ico");
    winresource::WindowsResource::new()
        .set_icon("../installer/klybbi.ico")
        .set("FileDescription", "Klybbi panel")
        .set("ProductName", "Klybbi")
        .compile()
        .unwrap();
}
