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

use base::config::keys;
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
    let mut default = Map::new();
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
        // The own server is reached through a reverse proxy with WebSocket
        // support: start with WebSocket (TCP) on and UDP off. Pre-set, not
        // locked: some machines work badly with WebSocket and need the
        // switches changed by hand (Settings > Network) or remotely.
        default.insert(keys::OPTION_ALLOW_WEBSOCKET.to_owned(), Value::from("Y"));
        default.insert(keys::OPTION_DISABLE_UDP.to_owned(), Value::from("Y"));
    }
    // Pre-set, not locked: with an update key built in, "Auto update" starts
    // ticked after install. Whoever installs can still untick it.
    if update_pub_key().is_some() {
        default.insert(keys::OPTION_ALLOW_AUTO_UPDATE.to_owned(), Value::from("Y"));
    }
    json!({
        "app-name": APP_NAME,
        "default-settings": Value::Object(default),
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
    fn websocket_on_and_udp_off_with_builtin_server_but_changeable() {
        let c = builtin_config();
        if has_builtin_server() {
            assert_eq!(c["default-settings"][keys::OPTION_ALLOW_WEBSOCKET], "Y");
            assert_eq!(c["default-settings"][keys::OPTION_DISABLE_UDP], "Y");
        }
        // Never locked: the switches must stay changeable.
        assert!(c["override-settings"].get(keys::OPTION_ALLOW_WEBSOCKET).is_none());
        assert!(c["override-settings"].get(keys::OPTION_DISABLE_UDP).is_none());
    }

    #[test]
    fn auto_update_preset_but_not_locked() {
        let c = builtin_config();
        let want = if update_pub_key().is_some() { "Y" } else { "" };
        assert_eq!(
            c["default-settings"][keys::OPTION_ALLOW_AUTO_UPDATE]
                .as_str()
                .unwrap_or(""),
            want
        );
        assert!(c["override-settings"]
            .get(keys::OPTION_ALLOW_AUTO_UPDATE)
            .is_none());
    }

    #[test]
    fn no_secret_looking_keys() {
        let c = builtin_config();
        for k in c["override-settings"].as_object().unwrap().keys() {
            assert!(!k.contains("password") && !k.contains("token"), "{k}");
        }
    }
}

// ---------------------------------------------------------------------------
// Updates: minisign signature check
// ---------------------------------------------------------------------------

/// minisign public key of the update signer (second line of the `.pub`
/// file). Public value, set at build time. Without it, auto-update is off.
const UPDATE_PUB_KEY: Option<&str> = option_env!("MASSIST_UPDATE_PUB_KEY");

pub fn update_pub_key() -> Option<&'static str> {
    value(UPDATE_PUB_KEY)
}

/// Updates come only from the releases of this GitHub repository.
pub const UPDATE_OWNER: &str = "MrMarkus42";
pub const UPDATE_REPO: &str = "m-assist";
pub const UPDATE_METADATA_FILE: &str = "m-assist-update.json";
/// The trusted comment of the metadata signature must be exactly this text
/// plus the release id, so a signature cannot be reused for another release.
pub const UPDATE_TRUSTED_COMMENT_PREFIX: &str = "m-assist-update ";

pub fn latest_release_url() -> String {
    format!("https://github.com/{UPDATE_OWNER}/{UPDATE_REPO}/releases/latest")
}

pub fn release_download_prefix(release_id: &str) -> String {
    format!("https://github.com/{UPDATE_OWNER}/{UPDATE_REPO}/releases/download/{release_id}/")
}

fn b64(s: &str) -> hbb_common::ResultType<Vec<u8>> {
    use hbb_common::base64::{engine::general_purpose::STANDARD, Engine as _};
    let bytes = STANDARD.decode(s.trim())?;
    if STANDARD.encode(&bytes) != s.trim() {
        hbb_common::bail!("non-canonical base64");
    }
    Ok(bytes)
}

/// Checks a minisign signature (`.minisig` text) over `data` with the given
/// minisign public key. Only the pre-hashed format ("ED", BLAKE2b-512, the
/// minisign default) is accepted. The trusted comment is covered by the
/// global signature and returned on success.
pub fn verify_minisign(
    pub_key: &str,
    data: &[u8],
    minisig: &str,
) -> hbb_common::ResultType<String> {
    use hbb_common::{
        bail,
        sodiumoxide::crypto::{generichash, sign},
    };
    hbb_common::sodiumoxide::init().map_err(|_| hbb_common::anyhow::anyhow!("sodium init"))?;

    let pk = b64(pub_key)?;
    if pk.len() != 42 || &pk[..2] != b"Ed" {
        bail!("invalid minisign public key");
    }
    let (key_id, pk) = (&pk[2..10], &pk[10..]);
    let pk = sign::PublicKey::from_slice(pk)
        .ok_or_else(|| hbb_common::anyhow::anyhow!("invalid public key"))?;

    let lines: Vec<&str> = minisig.lines().map(|l| l.trim_end_matches('\r')).collect();
    if lines.len() < 4 || !lines[0].starts_with("untrusted comment:") {
        bail!("invalid minisign signature file");
    }
    let sig = b64(lines[1])?;
    if sig.len() != 74 || &sig[..2] != b"ED" {
        bail!("unsupported minisign signature (pre-hashed ED required)");
    }
    if &sig[2..10] != key_id {
        bail!("update signed with an unknown key");
    }
    let Some(trusted) = lines[2].strip_prefix("trusted comment: ") else {
        bail!("missing trusted comment");
    };
    let global = b64(lines[3])?;
    if global.len() != 64 {
        bail!("invalid global signature");
    }

    let mut st = generichash::State::new(Some(64), None)
        .map_err(|_| hbb_common::anyhow::anyhow!("blake2b init"))?;
    st.update(data)
        .map_err(|_| hbb_common::anyhow::anyhow!("blake2b update"))?;
    let digest = st
        .finalize()
        .map_err(|_| hbb_common::anyhow::anyhow!("blake2b final"))?;

    let s1 = sign::Signature::from_bytes(&sig[10..])
        .map_err(|_| hbb_common::anyhow::anyhow!("invalid signature"))?;
    if !sign::verify_detached(&s1, digest.as_ref(), &pk) {
        bail!("update signature is not valid");
    }
    let mut global_msg = sig[10..].to_vec();
    global_msg.extend_from_slice(trusted.as_bytes());
    let s2 = sign::Signature::from_bytes(&global)
        .map_err(|_| hbb_common::anyhow::anyhow!("invalid signature"))?;
    if !sign::verify_detached(&s2, &global_msg, &pk) {
        bail!("trusted comment signature is not valid");
    }
    Ok(trusted.to_owned())
}

/// Test helper: signs `data` like minisign does; returns (public key, .minisig text).
#[cfg(test)]
pub(crate) fn test_sign(data: &[u8], trusted: &str) -> (String, String) {
    let (pk, sig, _) = minisign_tests::make(data, trusted);
    (pk, sig)
}

#[cfg(test)]
mod minisign_tests {
    use super::*;
    use hbb_common::{
        base64::{engine::general_purpose::STANDARD, Engine as _},
        sodiumoxide::crypto::{generichash, sign},
    };

    /// Builds a minisign-format key and signature the way minisign does.
    pub(super) fn make(data: &[u8], trusted: &str) -> (String, String, sign::SecretKey) {
        hbb_common::sodiumoxide::init().unwrap();
        let (pk, sk) = sign::gen_keypair();
        let id = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let mut p = b"Ed".to_vec();
        p.extend_from_slice(&id);
        p.extend_from_slice(pk.as_ref());
        let mut st = generichash::State::new(Some(64), None).unwrap();
        st.update(data).unwrap();
        let h = st.finalize().unwrap();
        let s1 = sign::sign_detached(h.as_ref(), &sk);
        let mut sig = b"ED".to_vec();
        sig.extend_from_slice(&id);
        sig.extend_from_slice(s1.to_bytes().as_ref());
        let mut g = s1.to_bytes().to_vec();
        g.extend_from_slice(trusted.as_bytes());
        let s2 = sign::sign_detached(&g, &sk);
        let text = format!(
            "untrusted comment: test\n{}\ntrusted comment: {}\n{}\n",
            STANDARD.encode(&sig),
            trusted,
            STANDARD.encode(s2.to_bytes())
        );
        (STANDARD.encode(&p), text, sk)
    }

    #[test]
    fn good_signature_passes() {
        let (pk, sig, _) = make(b"hello", "file:m-assist-update.json");
        assert_eq!(
            verify_minisign(&pk, b"hello", &sig).unwrap(),
            "file:m-assist-update.json"
        );
    }

    #[test]
    fn changed_data_fails() {
        let (pk, sig, _) = make(b"hello", "x");
        assert!(verify_minisign(&pk, b"hellO", &sig).is_err());
    }

    #[test]
    fn changed_trusted_comment_fails() {
        let (pk, sig, _) = make(b"hello", "version 1");
        let sig = sig.replace("version 1", "version 9");
        assert!(verify_minisign(&pk, b"hello", &sig).is_err());
    }

    #[test]
    fn other_key_fails() {
        let (_, sig, _) = make(b"hello", "x");
        let (pk2, _, _) = make(b"hello", "x");
        assert!(verify_minisign(&pk2, b"hello", &sig).is_err());
    }

    #[test]
    fn garbage_fails() {
        let (pk, _, _) = make(b"hello", "x");
        assert!(verify_minisign(&pk, b"hello", "").is_err());
        assert!(verify_minisign(&pk, b"hello", "untrusted comment: a\nAAAA\n\n\n").is_err());
        assert!(verify_minisign("not-a-key", b"hello", "x").is_err());
    }
}
