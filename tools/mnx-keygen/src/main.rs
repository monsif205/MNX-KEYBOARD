// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! mnx-keygen: makes the app signing key (RSA) and a self-signed certificate,
//! and can store both as GitHub secrets with the `gh` tool.
//!
//! Usage: mnx-keygen [--out DIR] [--bits 2048] [--days 10000] [--name TEXT] [--repo OWNER/REPO]
//! Writes DIR/mnx-key.pk8 (private key, PKCS#8 DER) and DIR/mnx-cert.pem.
//! With --repo it sets MNX_KEY_PK8_B64 and MNX_CERT_PEM_B64 on that repository.

use base64::Engine;
use rand::rngs::OsRng;
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, PKCS_RSA_SHA256};
use rsa::pkcs8::EncodePrivateKey;
use rsa::RsaPrivateKey;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Args {
    out: PathBuf,
    bits: usize,
    days: i64,
    name: String,
    repo: Option<String>,
}

fn parse() -> Result<Args, String> {
    let mut a = Args { out: PathBuf::from("."), bits: 2048, days: 10000, name: "MNX Keyboard".into(), repo: None };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--out" => a.out = PathBuf::from(value()?),
            "--bits" => a.bits = value()?.parse().map_err(|_| "bad --bits")?,
            "--days" => a.days = value()?.parse().map_err(|_| "bad --days")?,
            "--name" => a.name = value()?,
            "--repo" => a.repo = Some(value()?),
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    if a.bits < 2048 {
        return Err("--bits must be at least 2048".into());
    }
    Ok(a)
}

/// Stores `value` as a secret; the value goes through stdin, never the command line.
fn set_secret(repo: &str, name: &str, value: &str) -> Result<(), String> {
    let mut child = Command::new("gh")
        .args(["secret", "set", name, "-R", repo])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run gh: {e}"))?;
    child.stdin.take().ok_or("no stdin")?.write_all(value.as_bytes()).map_err(|e| e.to_string())?;
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err(format!("gh secret set {name} failed")) }
}

fn run() -> Result<(), String> {
    let a = parse()?;
    eprintln!("making a {}-bit RSA key (this can take a while on a phone)...", a.bits);
    let private = RsaPrivateKey::new(&mut OsRng, a.bits).map_err(|e| e.to_string())?;
    let pk8 = private.to_pkcs8_der().map_err(|e| e.to_string())?;
    let der = rustls_pki_types::PrivatePkcs8KeyDer::from(pk8.as_bytes().to_vec());
    let pair = KeyPair::from_pkcs8_der_and_sign_algo(&der, &PKCS_RSA_SHA256).map_err(|e| e.to_string())?;

    let mut params = CertificateParams::new(Vec::<String>::new()).map_err(|e| e.to_string())?;
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, a.name.as_str());
    dn.push(DnType::OrganizationName, "MNX");
    params.distinguished_name = dn;
    let now = time::OffsetDateTime::now_utc();
    params.not_before = now - time::Duration::days(1);
    params.not_after = now + time::Duration::days(a.days);
    let cert = params.self_signed(&pair).map_err(|e| e.to_string())?;
    let pem = cert.pem();

    std::fs::create_dir_all(&a.out).map_err(|e| e.to_string())?;
    let key_path = a.out.join("mnx-key.pk8");
    let cert_path = a.out.join("mnx-cert.pem");
    std::fs::write(&key_path, pk8.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::write(&cert_path, pem.as_bytes()).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600));
    }
    eprintln!("wrote {} and {}", key_path.display(), cert_path.display());

    if let Some(repo) = a.repo {
        let b64 = base64::engine::general_purpose::STANDARD;
        set_secret(&repo, "MNX_KEY_PK8_B64", &b64.encode(pk8.as_bytes()))?;
        set_secret(&repo, "MNX_CERT_PEM_B64", &b64.encode(pem.as_bytes()))?;
        eprintln!("secrets MNX_KEY_PK8_B64 and MNX_CERT_PEM_B64 set on {repo}");
    }
    eprintln!("keep mnx-key.pk8 safe: with a different key an installed app cannot be updated");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
