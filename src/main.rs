use std::env;
use std::process::Command;

const BASE_URL: &str = "https://api.infrai.cc";
const API_KEY_ENV: &str = "INFRAI_API_KEY";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bucket {
    Control,
    Treatment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    MissingInput(&'static str),
    Transport(String),
    Api { code: String, status: u16 },
    InvalidResponse(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SellerAsset {
    pub sku: String,
    pub seller_id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuyerUpdate {
    pub buyer_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderHandoff {
    pub order_id: String,
    pub asset: SellerAsset,
    pub update: BuyerUpdate,
    pub bucket: Bucket,
}

pub fn assign_bucket(user_id: &str, experiment: &str) -> Bucket {
    let mut hash: u64 = 14695981039346656037;
    for byte in format!("{experiment}:{user_id}").bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    if hash % 100 < 50 { Bucket::Treatment } else { Bucket::Control }
}

pub fn build_handoff(order_id: &str, user_id: &str, flag_key: &str) -> OrderHandoff {
    let bucket = assign_bucket(user_id, flag_key);
    let asset = SellerAsset {
        sku: "seller-pack-001".into(),
        seller_id: "seller-17".into(),
        title: "Marketplace starter asset".into(),
    };
    let message = match bucket {
        Bucket::Treatment => "Your order is ready for the new handoff flow.".into(),
        Bucket::Control => "Your order is ready for the current handoff flow.".into(),
    };
    OrderHandoff {
        order_id: order_id.into(),
        asset,
        update: BuyerUpdate { buyer_id: user_id.into(), message },
        bucket,
    }
}

fn api_get(path: &str, query: Option<&str>) -> Result<String, ServiceError> {
    let key = env::var(API_KEY_ENV).map_err(|_| ServiceError::MissingInput(API_KEY_ENV))?;
    let url = match query {
        Some(value) => format!("{BASE_URL}{path}?{value}"),
        None => format!("{BASE_URL}{path}"),
    };
    let mut delay = 1u64;
    for attempt in 0..3 {
        let output = Command::new("curl")
            .args(["-sS", "-X", "GET", "-w", "\n%{http_code}", "-H"])
            .arg(format!("Authorization: Bearer {key}"))
            .arg(&url)
            .output()
            .map_err(|error| ServiceError::Transport(error.to_string()))?;
        if !output.status.success() {
            return Err(ServiceError::Transport(String::from_utf8_lossy(&output.stderr).into()));
        }
        let raw = String::from_utf8_lossy(&output.stdout).to_string();
        let (body, status_text) = raw.rsplit_once('\n').ok_or_else(|| ServiceError::InvalidResponse(raw.clone()))?;
        let status: u16 = status_text.parse().map_err(|_| ServiceError::InvalidResponse(raw.clone()))?;
        // Decode the application envelope before interpreting HTTP status.
        if body.contains("\"ok\":true") || body.contains("\"ok\": true") {
            return Ok(body.to_string());
        }
        let code = api_error_code(body).unwrap_or_else(|| "API_ERROR".into());
        if status == 429 && attempt < 2 {
            std::thread::sleep(std::time::Duration::from_secs(delay));
            delay *= 2;
            continue;
        }
        return Err(ServiceError::Api { code, status });
    }
    Err(ServiceError::Transport("retry budget exhausted".into()))
}

fn api_error_code(body: &str) -> Option<String> {
    let error = body.split_once("\"error\"")?.1;
    let code = error.split_once("\"code\"")?.1;
    let value = code.split_once(':')?.1.trim_start();
    let value = value.strip_prefix('"')?;
    let end = value.find('"')?;
    Some(value[..end].to_string())
}

fn main() -> Result<(), ServiceError> {
    let mut args = env::args().skip(1);
    let user_id = args.next().ok_or(ServiceError::MissingInput("user_id"))?;
    let flag_key = args.next().ok_or(ServiceError::MissingInput("flag_key"))?;
    let order_id = args.next().unwrap_or_else(|| "order-1001".into());
    let assignment = api_get(&format!("/v1/flags/get_value/{flag_key}"), Some(&format!("user_id={user_id}")))?;
    let identity = api_get(&format!("/v1/auth/user/get/{user_id}"), None)?;
    let handoff = build_handoff(&order_id, &user_id, &flag_key);
    println!("assignment envelope: {assignment}");
    println!("identity envelope: {identity}");
    println!("handoff order={} bucket={:?} sku={} buyer={}", handoff.order_id, handoff.bucket, handoff.asset.sku, handoff.update.buyer_id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_buyer_stays_in_the_same_bucket_for_the_handoff() {
        let first = build_handoff("order-a", "buyer-88", "marketplace-handoff");
        let second = build_handoff("order-b", "buyer-88", "marketplace-handoff");
        assert_eq!(first.bucket, second.bucket);
        assert_eq!(first.update.buyer_id, second.update.buyer_id);
    }

    #[test]
    fn reads_code_from_the_documented_error_envelope() {
        let body = r#"{"ok":false,"error":{"code":"FLAG_NOT_FOUND","message":"missing"}}"#;
        assert_eq!(api_error_code(body), Some("FLAG_NOT_FOUND".into()));
    }
}
