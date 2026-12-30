fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=assets/Telei.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("assets/Telei.ico")
            .set("ProductName", "Telei")
            .set("FileDescription", "Telei · Constelação")
            .compile()
            .expect("Não foi possível incorporar o ícone do Telei");
    }
}
