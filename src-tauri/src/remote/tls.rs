//! The PC's own certificate for GAMEVAULT REMOTE. Created once and kept in the
//! app data folder; the phone trusts exactly this certificate (its SHA-256 is in
//! the pairing QR), so no certificate authority is involved.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};

pub struct Identity {
    pub cert: Vec<u8>,
    pub key: Vec<u8>,
}

impl Identity {
    /// SHA-256 of the certificate as lower-case hex.
    pub fn fingerprint(&self) -> String {
        Sha256::digest(&self.cert)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    pub fn server_config(&self) -> Result<Arc<rustls::ServerConfig>, String> {
        // ring: no native build tools needed on Windows.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let cfg = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(self.cert.clone())],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key.clone())),
            )
            .map_err(|e| e.to_string())?;
        Ok(Arc::new(cfg))
    }
}

/// Loads the certificate from `dir`, or creates a new one.
pub fn load_or_create(dir: &Path) -> Result<Identity, String> {
    let (cp, kp) = (dir.join("remote-cert.der"), dir.join("remote-key.der"));
    if let (Ok(cert), Ok(key)) = (fs::read(&cp), fs::read(&kp)) {
        if !cert.is_empty() && !key.is_empty() {
            return Ok(Identity { cert, key });
        }
    }
    let id = generate()?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    fs::write(&cp, &id.cert).map_err(|e| e.to_string())?;
    fs::write(&kp, &id.key).map_err(|e| e.to_string())?;
    Ok(id)
}

pub fn generate() -> Result<Identity, String> {
    let ck = rcgen::generate_simple_self_signed(vec!["gamevault.local".to_string()])
        .map_err(|e| e.to_string())?;
    Ok(Identity {
        cert: ck.cert.der().to_vec(),
        key: ck.key_pair.serialize_der(),
    })
}

/// Private IPv4 addresses of this PC (the phone tries them in this order).
pub fn local_addresses() -> Vec<String> {
    let mut v: Vec<std::net::Ipv4Addr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback())
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(a) if a.is_private() => Some(a),
            _ => None,
        })
        .collect();
    // Home networks (192.168.x.x) first, virtual adapters (often 172.x) last.
    v.sort_by_key(|a| match a.octets()[0] {
        192 => 0,
        10 => 1,
        _ => 2,
    });
    v.dedup();
    v.into_iter().map(|a| a.to_string()).collect()
}
