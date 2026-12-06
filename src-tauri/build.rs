fn main() {
    // OAuth client ids are baked in with option_env!; rebuild when CI sets them.
    for var in ["PMV_DROPBOX_APP_KEY", "PMV_GOOGLE_CLIENT_ID", "PMV_GOOGLE_CLIENT_SECRET"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    tauri_build::build()
}
