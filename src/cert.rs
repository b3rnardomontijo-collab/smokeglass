use crate::{data_dir, AppResult};
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    KeyPair, KeyUsagePurpose,
};
use serde::{Deserialize, Serialize};
use std::{fs, sync::Arc};
use time::{Duration, OffsetDateTime};
use tokio_rustls::{
    rustls::{
        pki_types::{CertificateDer, PrivatePkcs8KeyDer},
        ServerConfig,
    },
    TlsAcceptor,
};
#[derive(Serialize, Deserialize)]
pub struct Identity {
    ip: String,
    until: i64,
    pub root: Vec<u8>,
    cert: Vec<u8>,
    key: Vec<u8>,
}
fn dn(name: &str) -> DistinguishedName {
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, name);
    dn
}
fn create(ip: &str) -> AppResult<Identity> {
    let now = OffsetDateTime::now_utc();
    let mut ca = CertificateParams::default();
    ca.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    ca.distinguished_name = dn(&format!("Smoke Glass {}", &crate::auth::secret()[..8]));
    let from = now - Duration::days(1);
    let until = now + Duration::days(180);
    ca.not_before = from;
    ca.not_after = now + Duration::days(366);
    ca.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let signing = KeyPair::generate()?;
    let issuer = ca.self_signed(&signing)?;
    let mut leaf = CertificateParams::new(vec![ip.to_owned()])?;
    leaf.distinguished_name = dn(ip);
    leaf.not_before = from;
    leaf.not_after = until;
    leaf.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let key = KeyPair::generate()?;
    let cert = leaf.signed_by(&key, &issuer, &signing)?;
    // Never store the signing key. Reissue a new pair if this LAN address changes.
    let wrapped = crate::spotify::crypt(&key.serialize_der(), true).map_err(|e| e.to_string())?;
    Ok(Identity {
        ip: ip.into(),
        until: until.unix_timestamp(),
        root: issuer.der().to_vec(),
        cert: cert.der().to_vec(),
        key: wrapped,
    })
}
pub fn load(ip: &str) -> AppResult<(TlsAcceptor, Vec<u8>, bool)> {
    let path = data_dir().join("identity.json");
    let old = fs::read(&path)
        .ok()
        .and_then(|s| serde_json::from_slice::<Identity>(&s).ok());
    let existed = path.exists();
    let mut renewed = false;
    let id = match old {
        Some(i) if i.ip == ip && i.until > OffsetDateTime::now_utc().unix_timestamp() + 86400 => i,
        _ => {
            renewed = existed;
            let i = create(ip)?;
            fs::write(path, serde_json::to_vec(&i)?)?;
            i
        }
    };
    fs::write(data_dir().join("SmokeGlass.cer"), &id.root)?;
    let plain = crate::spotify::crypt(&id.key, false).map_err(|e| e.to_string())?;
    let cfg = ServerConfig::builder_with_provider(Arc::new(
        tokio_rustls::rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(
        vec![CertificateDer::from(id.cert)],
        PrivatePkcs8KeyDer::from(plain).into(),
    )?;
    Ok((TlsAcceptor::from(Arc::new(cfg)), id.root, renewed))
}
