use std::io::{self, Read};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};
use waki::Client;

#[derive(Deserialize)]
struct Input {
    #[serde(default)] state: Value,
    #[serde(default)] params: Value,
}

fn main() {
    // ---------- read stdin ----------
    let mut buf = String::new();
    let _ = io::stdin().read_to_string(&mut buf);
    let input: Input = serde_json::from_str(&buf)
        .unwrap_or(Input { state: Value::Null, params: Value::Null });

    // ---------- resolve token ----------
    // Prefer params.do_access_token, accept params.do_token, then env DO_TOKEN/do_access_token
    let token = input.params.get("do_access_token").and_then(|v| v.as_str())
        .or_else(|| input.params.get("do_token").and_then(|v| v.as_str()))
        .map(|s| s.to_string())
        .or_else(|| std::env::var("DO_TOKEN").ok())
        .or_else(|| std::env::var("do_access_token").ok());

    if token.as_deref().unwrap_or("").is_empty() {
        eprintln!("Error: missing DigitalOcean token: provide params.do_access_token (preferred) or params.do_token, or set env DO_TOKEN");
        return;
    }
    let token = token.unwrap();

    // ---------- params ----------
    let name = input.params.get("name").and_then(|v| v.as_str()).unwrap_or("starthub-vpc");
    let region = input.params.get("region").and_then(|v| v.as_str()).unwrap_or("nyc1");
    let ip_range = input.params.get("ip_range").and_then(|v| v.as_str());
    let description = input.params.get("description").and_then(|v| v.as_str());

    // ---------- build request body ----------
    let mut req_body = json!({ "name": name, "region": region });
    if let Some(ip) = ip_range { req_body["ip_range"] = Value::String(ip.to_string()); }
    if let Some(desc) = description { req_body["description"] = Value::String(desc.to_string()); }

    // ---------- call DO API ----------
    let resp = Client::new()
        .post("https://api.digitalocean.com/v2/vpcs")
        .headers([
            ("Content-Type", "application/json"),
            ("Accept", "application/json"),
            ("Authorization", &format!("Bearer {}", token)),
        ])
        .json(&req_body)
        .connect_timeout(Duration::from_secs(15))
        .send();

    match resp {
        Ok(r) => {
            let status = r.status_code();
            let body = r.body().unwrap_or_default();
            let body_json: Value = serde_json::from_slice(&body)
                .unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&body) }));

            if (200..300).contains(&status) {
                // vpc.id is a string UUID
                let vpc_id = body_json
                    .get("vpc").and_then(|v| v.get("id")).and_then(|v| v.as_str())
                    .unwrap_or_default();

                if vpc_id.is_empty() {
                    eprintln!("Error: VPC id not found in response");
                    eprintln!("{}", serde_json::to_string_pretty(&body_json).unwrap());
                    return;
                }

                // ✅ Emit flat outputs matching the manifest
                println!("::starthub:state::{}", json!({ "vpc_id": vpc_id }).to_string());

                // Human-friendly logs to stderr
                let vpc_name = body_json.get("vpc").and_then(|v| v.get("name")).and_then(|v| v.as_str()).unwrap_or(name);
                eprintln!("Created VPC '{}' ({}) in region {}", vpc_name, vpc_id, region);
            } else {
                eprintln!("DigitalOcean API returned status {}", status);
                eprintln!("{}", serde_json::to_string_pretty(&body_json).unwrap());
            }
        }
        Err(e) => {
            eprintln!("Request error: {}", e);
        }
    }
}
