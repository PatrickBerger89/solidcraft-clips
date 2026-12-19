//! Clips / Clips, un plugin SolidCraft : un clip à imprimer qui tient un tube, une planche ou des
//! câbles, à visser, à coller ou seul ([`clip`]).
//!
//! La fenêtre est en français ou en anglais, au choix en haut ([`langue`]) ; le plugin retient la
//! dernière langue employée dans le réglage par utilisateur de SolidCraft (`user-storage@0.1`).

pub mod clip;
pub mod formulaire;
pub mod forme;
pub mod langue;

use langue::{Lang, LANG};
pub use omicore::{Failure, Host};
use serde_json::{json, Value};

/// Les commandes SolidCraft que le plugin appelle : la liste `runtime.commands` du manifeste,
/// triée. SolidCraft refuse toutes les autres.
pub const OWN: [&str; 10] = [
    "browser.visibility",
    "component.activate",
    "component.create",
    "component.list",
    "document.inspect",
    "occurrence.move",
    "plugin.preview",
    "solid.extrude",
    "solid.hole",
    "timeline.add",
];

pub const META: omicore::manifest::Meta = omicore::manifest::Meta {
    id: "clips",
    name: "Clips / Clips",
    version: env!("CARGO_PKG_VERSION"),
    description: "Clips à imprimer pour tubes, planches et câbles. / Printable clips for tubes, boards and cables.",
    min_host_version: "0.51.0",
    updates: "PatrickBerger89/solidcraft-clips",
    group_icon,
};

fn group_icon(_: &str) -> &'static str {
    "icons/clip.svg"
}

fn forms() -> Vec<omicore::schema::Entry> {
    vec![clip::SPEC.entry()]
}

fn run(host: &mut dyn Host, entry: &str, params: &Value) -> Result<Value, Failure> {
    match entry {
        "clip" => clip::build(host, params),
        _ => Err(Failure::Input("entry", "entrée inconnue / unknown entry".into())),
    }
}

/// Les réglages que le plugin garde pour l'utilisateur, hors des dessins : la langue.
pub trait Prefs {
    fn get(&mut self, key: &str) -> Option<Value>;
    fn set(&mut self, key: &str, value: Value);
}

/// Le `plugin.json` du plugin : avec son dépôt de mises à jour, avec le réglage par utilisateur.
pub fn plugin_json() -> String {
    let text = omicore::manifest::manifest(&META, &forms(), &OWN, true);
    let mut json: Value = serde_json::from_str(&text).expect("manifeste JSON");
    if let Some(map) = json.as_object_mut() {
        if let Some(caps) = map.get_mut("capabilities").and_then(Value::as_array_mut) {
            caps.push(Value::from("user-storage@0.1"));
        }
        // Sans groupe dans le ruban : un groupe d'une seule entrée s'ouvre en menu (deux clics au
        // lieu d'un) ; sans groupe, l'entrée est un bouton simple, avec son icône.
        if let Some(runtime) = map.get_mut("runtime").and_then(Value::as_object_mut) {
            runtime.shift_remove("ribbon_groups");
        }
    }
    serde_json::to_string_pretty(&json).expect("manifeste JSON") + "
"
}

/// Lance l'entrée `entry`. Un nouveau clip retient la langue de sa fenêtre.
pub fn execute(host: &mut dyn Host, prefs: &mut dyn Prefs, entry: &str, params: &Value) -> Result<Value, Failure> {
    if entry == "clip" && params.get(LANG).is_some() {
        prefs.set(LANG, json!(Lang::of(params).code()));
    }
    run(host, entry, params)
}

fn inner_hook(_: &mut dyn Host, entry: &str, values: &Value) -> Result<Value, Failure> {
    Ok(match entry {
        "clip" => clip::SPEC.hook(values, clip::adjust, clip::note),
        _ => json!({}),
    })
}

/// La réponse au dialogue pour l'entrée `entry` : la langue s'ouvre sur la dernière employée,
/// sauf si les valeurs la donnent.
pub fn update_fields(host: &mut dyn Host, prefs: &mut dyn Prefs, entry: &str, values: &Value) -> Result<Value, Failure> {
    let mut out = inner_hook(host, entry, values)?;
    if entry == "clip" {
        if let Some(map) = out.as_object_mut() {
            if !map.contains_key(LANG) {
                let remembered = Lang::named(prefs.get(LANG).as_ref().and_then(Value::as_str));
                map.insert(LANG.into(), json!({"default": remembered.code()}));
            }
        }
    }
    Ok(out)
}

/// Le composant WebAssembly (monde `command-dialog-plugin`), sur le modèle de la macro
/// `command_plugin!` d'omicore (licence MIT), avec en plus le réglage par utilisateur.
#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ world: "command-dialog-plugin", path: "../../wit" });

    use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};
    use craft::plugin::{commands, control, forms, log, storage, user_storage};
    use omicore::{Failure, Host};
    use serde_json::Value;

    struct Wasm;
    impl Host for Wasm {
        fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
            match commands::run(command, &args.to_string()) {
                Ok(_) if omicore::UNREAD.contains(&command) => Ok(Value::Null),
                Ok(text) => Ok(serde_json::from_str(&text).unwrap_or(Value::Null)),
                Err(e) => Err(Failure::Command(command.to_string(), format!("{e:?}"))),
            }
        }
        fn progress(&mut self, fraction: f32, message: &str) {
            control::progress(fraction, message);
        }
        fn cancelled(&mut self) -> bool {
            control::cancelled()
        }
        fn open_form(&mut self, entry: &str, params: &Value) -> Result<(), Failure> {
            forms::open(entry, &params.to_string()).map_err(|e| Failure::Command("forms.open".into(), format!("{e:?}")))
        }
        fn log(&mut self, level: omicore::Level, message: &str) {
            let level = match level {
                omicore::Level::Info => log::Level::Info,
                omicore::Level::Warn => log::Level::Warn,
                omicore::Level::Error => log::Level::Error,
            };
            log::log(level, message);
        }
        fn read_data(&mut self, offset: u64, len: u32) -> Result<Vec<u8>, Failure> {
            storage::get_document(None, offset, len).map_err(|e| Failure::Command("storage.get-document".into(), format!("{e:?}")))
        }
    }

    /// Le réglage par utilisateur : une erreur de lecture ou d'écriture laisse la langue par
    /// défaut, sans empêcher de construire.
    struct User;
    impl crate::Prefs for User {
        fn get(&mut self, key: &str) -> Option<Value> {
            user_storage::get(key).ok().flatten().and_then(|text| serde_json::from_str(&text).ok())
        }
        fn set(&mut self, key: &str, value: Value) {
            let _ = user_storage::set(key, &value.to_string());
        }
    }

    fn parse(field: &str, text: &str) -> Result<Value, PluginError> {
        serde_json::from_str(text).map_err(|e| PluginError::InvalidInput(FieldFailure { field: field.into(), reason: e.to_string() }))
    }

    fn reply(result: Result<Value, Failure>) -> Result<String, PluginError> {
        match result {
            Ok(v) => Ok(v.to_string()),
            Err(Failure::Input(field, reason)) => Err(PluginError::InvalidInput(FieldFailure { field: field.into(), reason })),
            Err(Failure::Command(command, reason)) => {
                log::log(log::Level::Error, &format!("{command} failed: {reason}"));
                Err(PluginError::CommandFailed(CommandFailure { command, reason }))
            }
            Err(Failure::Cancelled) => Err(PluginError::Cancelled),
            Err(Failure::Unsupported(reason)) => Err(PluginError::Unsupported(reason)),
        }
    }

    struct Plugin;
    impl exports::craft::plugin::entry::Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params = parse("params", &params)?;
            reply(crate::execute(&mut Wasm, &mut User, &entry, &params))
        }
    }

    impl exports::craft::plugin::dialog_provider::Guest for Plugin {
        fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
            let values = parse("values", &values)?;
            reply(crate::update_fields(&mut Wasm, &mut User, &entry, &values))
        }
    }

    export!(Plugin);
}

#[cfg(test)]
mod tests;
