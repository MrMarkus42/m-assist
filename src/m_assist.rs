//! M-Assist: built-in server settings.
//!
//! The server values are not stored in the source code. They are read from
//! environment variables at build time (CI variables), so the public
//! repository holds no infrastructure details. Only public values belong
//! here: server addresses and the server's PUBLIC key. Private keys,
//! tokens or passwords must never be passed in.
//!
//! All values are applied as "override" settings. Overridden settings cannot
//! be saved by the UI, the command line (`--option`, `--config`) or a remote
//! configuration change, so nobody can point the client at another server.

use hbb_common::config::keys;
use serde_json::{json, Map, Value};

pub const APP_NAME: &str = "M-Assist";

const RENDEZVOUS_SERVER: Option<&str> = option_env!("MASSIST_RENDEZVOUS_SERVER");
const RELAY_SERVER: Option<&str> = option_env!("MASSIST_RELAY_SERVER");
const API_SERVER: Option<&str> = option_env!("MASSIST_API_SERVER");
const PUB_KEY: Option<&str> = option_env!("MASSIST_PUB_KEY");

fn value(v: Option<&'static str>) -> Option<&'static str> {
    v.map(str::trim).filter(|v| !v.is_empty())
}

/// True when this build carries a built-in server.
pub fn has_builtin_server() -> bool {
    value(RENDEZVOUS_SERVER).is_some()
}

/// The configuration in the same layout the custom-client loader uses.
pub fn builtin_config() -> Value {
    let mut over = Map::new();
    for (k, v) in [
        (keys::OPTION_CUSTOM_RENDEZVOUS_SERVER, RENDEZVOUS_SERVER),
        (keys::OPTION_RELAY_SERVER, RELAY_SERVER),
        (keys::OPTION_API_SERVER, API_SERVER),
        (keys::OPTION_KEY, PUB_KEY),
    ] {
        if let Some(v) = value(v) {
            over.insert(k.to_owned(), Value::from(v));
        }
    }
    // Wanted by the owner: settings may be changed from the controlling side.
    over.insert(
        keys::OPTION_ALLOW_REMOTE_CONFIG_MODIFICATION.to_owned(),
        Value::from("Y"),
    );
    if has_builtin_server() {
        // The server fields are locked anyway; hiding them avoids confusion.
        over.insert(keys::OPTION_HIDE_SERVER_SETTINGS.to_owned(), Value::from("Y"));
    }
    json!({
        "app-name": APP_NAME,
        "override-settings": Value::Object(over),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_config_modification_is_always_allowed() {
        let c = builtin_config();
        assert_eq!(c["app-name"], APP_NAME);
        assert_eq!(
            c["override-settings"][keys::OPTION_ALLOW_REMOTE_CONFIG_MODIFICATION],
            "Y"
        );
    }

    #[test]
    fn no_secret_looking_keys() {
        let c = builtin_config();
        for k in c["override-settings"].as_object().unwrap().keys() {
            assert!(!k.contains("password") && !k.contains("token"), "{k}");
        }
    }
}
