//! Conector opcional de Google Contacts mediante OAuth 2.0 PKCE + loopback HTTP + Google People API.
//! Los contactos recuperados se mantienen únicamente en memoria durante la sesión (sin caché en disco).

use crate::config::app_data_file_path;
use crate::ipc::RemoteContactEntry;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const BUILTIN_GOOGLE_CLIENT_ID: Option<&str> = option_env!("NFC_BRIDGE_GOOGLE_CLIENT_ID");

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GoogleOAuthClientConfig {
    pub client_id: String,
    #[serde(default)]
    pub client_secret: String,
}

pub fn google_client_config_path() -> PathBuf {
    app_data_file_path("tools_google_oauth_client.json")
}

pub fn load_google_client_config() -> GoogleOAuthClientConfig {
    if let Ok(raw) = std::fs::read_to_string(google_client_config_path()) {
        if let Ok(cfg) = serde_json::from_str::<GoogleOAuthClientConfig>(&raw) {
            if !cfg.client_id.trim().is_empty() {
                return cfg;
            }
        }
    }
    if let Some(cid) = BUILTIN_GOOGLE_CLIENT_ID.filter(|s| !s.trim().is_empty()) {
        return GoogleOAuthClientConfig {
            client_id: cid.trim().to_string(),
            client_secret: String::new(),
        };
    }
    GoogleOAuthClientConfig::default()
}

pub fn save_google_client_config(cfg: &GoogleOAuthClientConfig) {
    let path = google_client_config_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(path, json);
    }
}

pub async fn connect_and_fetch_google_contacts(
    cfg: GoogleOAuthClientConfig,
    lang_is_es: bool,
) -> Result<Vec<RemoteContactEntry>, String> {
    let client_id = cfg.client_id.trim().to_string();
    if client_id.is_empty() {
        return Err(if lang_is_es {
            "Configura un Google OAuth Client ID (Desktop) para conectar Google Contacts.".to_string()
        } else {
            "Configure a Google OAuth Client ID (Desktop) to connect Google Contacts.".to_string()
        });
    }

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("Loopback bind failed: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Loopback addr failed: {e}"))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}");

    let verifier = generate_pkce_verifier();
    let challenge = pkce_s256_challenge(&verifier);
    let state_nonce = format!("{port}_{}", verifier.chars().take(12).collect::<String>());

    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&code_challenge={}&code_challenge_method=S256&access_type=online&prompt=select_account&state={}",
        percent_encode(&client_id),
        percent_encode(&redirect_uri),
        percent_encode("https://www.googleapis.com/auth/contacts.readonly"),
        percent_encode(&challenge),
        percent_encode(&state_nonce),
    );

    open_system_browser(&auth_url)?;

    let code = tokio::time::timeout(Duration::from_secs(180), async move {
        loop {
            let (mut stream, _) = listener
                .accept()
                .await
                .map_err(|e| format!("Loopback accept failed: {e}"))?;
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).await.unwrap_or(0);
            if n == 0 {
                continue;
            }
            let req = String::from_utf8_lossy(&buf[..n]);
            let first_line = req.lines().next().unwrap_or("");
            let path = first_line.split_whitespace().nth(1).unwrap_or("/");
            if path.starts_with("/favicon") {
                let _ = stream
                    .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
                continue;
            }
            let query = path.split_once('?').map(|(_, q)| q).unwrap_or("");
            let mut found_code = None;
            let mut found_err = None;
            let mut found_state = None;
            for pair in query.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    let dv = percent_decode(v);
                    match k {
                        "code" => found_code = Some(dv),
                        "error" => found_err = Some(dv),
                        "state" => found_state = Some(dv),
                        _ => {}
                    }
                }
            }
            let ok_html = if lang_is_es {
                "<html><body style='font-family:sans-serif;background:#141416;color:#f4f4f5;padding:32px'><h2>Google Contacts conectado</h2><p>Ya puedes volver a NFC Bridge Tools y cerrar esta pestaña.</p></body></html>"
            } else {
                "<html><body style='font-family:sans-serif;background:#141416;color:#f4f4f5;padding:32px'><h2>Google Contacts connected</h2><p>You can return to NFC Bridge Tools and close this tab.</p></body></html>"
            };
            let err_html = "<html><body style='font-family:sans-serif;background:#141416;color:#fca5a5;padding:32px'><h2>Authorization cancelled</h2></body></html>";
            if let Some(err) = found_err {
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    err_html.len(),
                    err_html
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                return Err(format!("OAuth error: {err}"));
            }
            if let Some(c) = found_code {
                if found_state.as_deref() != Some(state_nonce.as_str()) {
                    return Err("OAuth state mismatch".to_string());
                }
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    ok_html.len(),
                    ok_html
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                return Ok(c);
            }
            let _ = stream
                .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
        }
    })
    .await
    .map_err(|_| {
        if lang_is_es {
            "Tiempo de espera agotado al autenticar Google Contacts.".to_string()
        } else {
            "Timed out waiting for Google Contacts authorization.".to_string()
        }
    })??;

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;

    let mut form: Vec<(&str, String)> = vec![
        ("code", code),
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
        ("grant_type", "authorization_code".to_string()),
        ("code_verifier", verifier),
    ];
    if !cfg.client_secret.trim().is_empty() {
        form.push(("client_secret", cfg.client_secret.trim().to_string()));
    }

    let tok_resp = http
        .post("https://oauth2.googleapis.com/token")
        .form(&form)
        .send()
        .await
        .map_err(|e| format!("Token exchange failed: {e}"))?;
    let tok_json: Value = tok_resp
        .json()
        .await
        .map_err(|e| format!("Token JSON invalid: {e}"))?;
    let access_token = tok_json
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            let err_desc = tok_json
                .get("error_description")
                .or_else(|| tok_json.get("error"))
                .and_then(|v| v.as_str())
                .unwrap_or("No access_token returned");
            format!("Google OAuth: {err_desc}")
        })?;

    let people_resp = http
        .get("https://people.googleapis.com/v1/people/me/connections")
        .query(&[
            ("pageSize", "250"),
            (
                "personFields",
                "names,phoneNumbers,emailAddresses,organizations,addresses,urls",
            ),
        ])
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| format!("People API failed: {e}"))?;
    if !people_resp.status().is_success() {
        return Err(format!("People API HTTP {}", people_resp.status()));
    }
    let root: Value = people_resp
        .json()
        .await
        .map_err(|e| format!("People JSON invalid: {e}"))?;
    let mut out = Vec::new();
    if let Some(conns) = root.get("connections").and_then(|v| v.as_array()) {
        for person in conns {
            let name = person
                .get("names")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|n| n.get("displayName"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let phone = person
                .get("phoneNumbers")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|n| n.get("value"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let email = person
                .get("emailAddresses")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|n| n.get("value"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let org = person
                .get("organizations")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|n| n.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let address = person
                .get("addresses")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|n| n.get("formattedValue"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let website = person
                .get("urls")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|n| n.get("value"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if name.is_empty() && phone.is_empty() && email.is_empty() {
                continue;
            }
            out.push(RemoteContactEntry {
                name,
                org,
                phone,
                email,
                address,
                website,
            });
        }
    }
    out.sort_by_key(|c| c.name.to_ascii_lowercase());
    Ok(out)
}

fn open_system_browser(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::platform::hidden_command("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map_err(|e| format!("Could not launch browser: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Err("Browser launch only supported on Windows".to_string())
    }
}

fn generate_pkce_verifier() -> String {
    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(1_700_000_000_000_000);
    let pid = std::process::id() as u128;
    let seed = sha256_bytes(&format!("{ns}:{pid}:nfc_bridge_pkce_v1").into_bytes());
    let seed2 = sha256_bytes(&seed);
    let mut raw = Vec::with_capacity(48);
    raw.extend_from_slice(&seed);
    raw.extend_from_slice(&seed2[..16]);
    base64url_no_pad(&raw)
}

pub fn pkce_s256_challenge(verifier: &str) -> String {
    let digest = sha256_bytes(verifier.as_bytes());
    base64url_no_pad(&digest)
}

fn base64url_no_pad(data: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((data.len() * 4).div_ceil(3));
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((n >> 18) & 63) as usize] as char);
        out.push(TBL[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TBL[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TBL[(n & 63) as usize] as char);
        }
    }
    out
}

fn sha256_bytes(msg: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (msg.len() as u64) * 8;
    let mut padded = msg.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, val) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&val.to_be_bytes());
    }
    out
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

#[cfg(test)]
mod tests {
    use super::{pkce_s256_challenge, sha256_bytes};

    #[test]
    fn test_sha256_and_pkce_rfc7636_vector() {
        // RFC 7636 Appendix B test vector
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_s256_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(sha256_bytes(b"abc")[0], 0xBA);
    }
}
