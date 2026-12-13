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
/// Tailscale gives every device an address in 100.64.0.0/10 (reachable over mobile data).
pub fn is_tailscale(a: &std::net::Ipv4Addr) -> bool {
    let o = a.octets();
    o[0] == 100 && (64..128).contains(&o[1])
}

/// The PC's Tailscale address, if Tailscale runs.
pub fn tailscale_address() -> Option<String> {
    local_addresses().into_iter().find(|a| {
        a.parse::<std::net::Ipv4Addr>()
            .map(|x| is_tailscale(&x))
            .unwrap_or(false)
    })
}

pub fn local_addresses() -> Vec<String> {
    let mut v: Vec<std::net::Ipv4Addr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback())
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(a) if a.is_private() || is_tailscale(&a) => Some(a),
            _ => None,
        })
        .collect();
    // Home networks (192.168.x.x) first, virtual adapters (often 172.x) after them,
    // Tailscale last: the phone tries the WLAN first and uses Tailscale on the go.
    v.sort_by_key(|a| match a.octets()[0] {
        _ if is_tailscale(a) => 3,
        192 => 0,
        10 => 1,
        _ => 2,
    });
    v.dedup();
    v.into_iter().map(|a| a.to_string()).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn tailscale_range() {
        let t = |s: &str| super::is_tailscale(&s.parse().unwrap());
        assert!(t("100.64.0.1") && t("100.101.12.7") && t("100.127.255.254"));
        assert!(!t("100.63.0.1") && !t("100.128.0.1") && !t("192.168.178.20"));
    }
}
