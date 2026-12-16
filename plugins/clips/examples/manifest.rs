//! Écrit le plugin.json du plugin : `cargo run --quiet -p clips --example clips-manifest`.

fn main() {
    print!("{}", clips::plugin_json());
}
