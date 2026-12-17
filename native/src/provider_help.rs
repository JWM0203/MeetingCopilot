//! Shared by the two transports and the settings sheet. Only fixed messages
//! and numeric HTTP status codes may cross the provider boundary.
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub code: &'static str,
    pub zh: &'static str,
    pub en: &'static str,
}

macro_rules! outcomes {
    ($($name:ident => ($zh:literal, $en:literal)),+ $(,)?) => {
        $(pub const $name: Outcome = Outcome { code: stringify!($name), zh: $zh, en: $en };)+
        pub const ALL: &[Outcome] = &[$($name),+];
    };
}

outcomes! {
    OK => ("连接成功", "Connected"),
    INVALID_KEY => ("密钥无效或已过期。请在服务商控制台核对后重新粘贴完整密钥。", "Invalid or expired key. Paste a complete key from the provider console."),
    PERMISSION_DENIED => ("无访问权限。请检查服务是否开通、业务空间及模型授权。", "Access denied. Check service activation, workspace and model access."),
    INSUFFICIENT_BALANCE => ("余额或套餐额度不足。请在控制台检查账单和可用额度。", "Insufficient balance or credits. Check billing and quota in the console."),
    RATE_LIMITED => ("请求过于频繁。请稍后再试，或检查并发和速率限制。", "Rate limited. Wait before retrying and check concurrency limits."),
    MODEL_NOT_FOUND => ("找不到模型或接口。请重新选择预设，或核对地址和模型名。", "Model or endpoint unavailable. Reselect the preset or verify the URL and model."),
    REGION_MISMATCH => ("服务地区不匹配。请使用与密钥所属地区一致的地址。", "Region mismatch. Use the endpoint for the region that issued the key."),
    NETWORK_UNREACHABLE => ("无法连接服务。请检查网络、服务地址及防火墙。", "Cannot reach service. Check network, endpoint and firewall."),
    DNS_ERROR => ("域名解析失败。请核对域名和 DNS 设置。", "DNS lookup failed. Check the hostname and DNS settings."),
    TLS_ERROR => ("安全连接失败。请检查系统时间、证书及代理设置。", "TLS failed. Check system time, certificates and proxy settings."),
    PROXY_ERROR => ("代理连接失败。请核对代理地址、端口和运行状态。", "Proxy failed. Check its address and port and ensure it is running."),
    TIMEOUT => ("连接超时。请检查网络，稍后重试。", "Timed out. Check the network and retry later."),
    PROVIDER_ERROR => ("服务暂时异常。请检查服务商状态，稍后重试。", "Service error. Check provider status and retry later."),
    UNKNOWN_ERROR => ("无法确认原因。请核对接口格式，或复制诊断信息反馈。", "Unrecognized failure. Check API compatibility or copy diagnostics for support."),
    CONFIG_ERROR => ("请填写正确的服务地址、模型名和密钥。", "Check the endpoint, model name and API key."),
    LOCAL_ERROR => ("本地模型未就绪。请检查 Python 环境、依赖和模型文件。", "Local model unavailable. Check Python, dependencies and model files."),
}

impl Outcome {
    pub fn message(self) -> String {
        format!("{} · {} · {}", self.code, self.zh, self.en)
    }
    pub fn retryable(self) -> bool {
        matches!(
            self,
            RATE_LIMITED | TIMEOUT | NETWORK_UNREACHABLE | DNS_ERROR | PROVIDER_ERROR
        )
    }
}

// Honor HTTP status before secondary details, including rejected WS upgrades.
fn status_code(status: u16) -> Option<Outcome> {
    Some(match status {
        401 => INVALID_KEY,
        402 => INSUFFICIENT_BALANCE,
        403 => PERMISSION_DENIED,
        404 => MODEL_NOT_FOUND,
        407 => PROXY_ERROR,
        408 => TIMEOUT,
        429 => RATE_LIMITED,
        500..=599 => PROVIDER_ERROR,
        _ => return None,
    })
}

pub fn http(status: u16, body: &[u8]) -> String {
    let result = status_code(status).unwrap_or_else(|| {
        serde_json::from_slice::<Value>(body)
            .ok()
            .and_then(|v| provider(v.get("error").unwrap_or(&v)))
            .unwrap_or(if matches!(status, 400 | 422) {
                CONFIG_ERROR
            } else {
                UNKNOWN_ERROR
            })
    });
    format!("HTTP {status} · {}", result.message())
}

// Recognize only error fields. No echo, headers, IDs or arbitrary text are
// allowed into a string displayed to the user, even for a custom endpoint.
pub fn provider(error: &Value) -> Option<Outcome> {
    let mut text = String::new();
    for source in [
        error,
        &error["error_code"],
        &error["code"],
        &error["type"],
        &error["error_message"],
        &error["message"],
    ] {
        if let Some(s) = source.as_str() {
            text.extend(
                s.chars()
                    .take(1024)
                    .filter(|c| c.is_alphanumeric())
                    .map(|c| c.to_ascii_lowercase()),
            );
        }
    }
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    Some(
        if has(&[
            "invalidapikey",
            "unauthorized",
            "authenticationfailed",
            "authenticationerror",
            "apikeyisinvalid",
            "apikeyexpired",
            "密钥无效",
            "无效的apikey",
        ]) {
            INVALID_KEY
        } else if has(&[
            "regionmismatch",
            "regionnotsupported",
            "notavailableinyour",
            "notsupportedinyour",
            "地区不匹配",
            "区域不匹配",
        ]) {
            REGION_MISMATCH
        } else if has(&[
            "arrear",
            "insufficientbalance",
            "insufficientquota",
            "insufficientcredit",
            "insufficientfunds",
            "paymentrequired",
            "欠费",
            "余额不足",
            "额度不足",
        ]) {
            INSUFFICIENT_BALANCE
        } else if has(&[
            "accessdenied",
            "permissiondenied",
            "forbidden",
            "nopermission",
            "notauthorized",
            "workspace",
            "无权限",
            "未开通",
        ]) {
            PERMISSION_DENIED
        } else if has(&[
            "throttl",
            "ratelimit",
            "toomanyrequests",
            "请求过于频繁",
            "限流",
        ]) {
            RATE_LIMITED
        } else if has(&["unknownmodel", "模型不存在", "不支持的模型"])
            || (has(&["model"]) && has(&["notfound", "doesnotexist", "invalidparameter"]))
        {
            MODEL_NOT_FOUND
        } else if has(&[
            "internalerror",
            "internalservererror",
            "systemerror",
            "serviceunavailable",
            "badgateway",
            "系统繁忙",
            "服务异常",
        ]) {
            PROVIDER_ERROR
        } else {
            return None;
        },
    )
}

pub fn network(err: &reqwest::Error, proxy: bool) -> String {
    use std::error::Error;
    if err.is_timeout() {
        return TIMEOUT.message();
    }
    let mut cause = err.source();
    let mut reason = if proxy && err.is_connect() {
        PROXY_ERROR
    } else {
        NETWORK_UNREACHABLE
    };
    while let Some(e) = cause {
        let text = e.to_string().to_ascii_lowercase();
        if ["certificate", "tls", "ssl", "证书"]
            .iter()
            .any(|s| text.contains(s))
        {
            reason = TLS_ERROR;
            break;
        }
        if ["dns", "lookup address", "getaddrinfo", "未知的主机"]
            .iter()
            .any(|s| text.contains(s))
        {
            reason = DNS_ERROR;
        }
        cause = e.source();
    }
    reason.message()
}

// Reconstruct structured UI details from the worker's String channel. Ignore
// all unknown text instead of falling back to displaying it.
pub fn decode(input: &str) -> (Outcome, Option<u16>) {
    let (status, message) = input
        .strip_prefix("HTTP ")
        .and_then(|s| s.split_once(" · "))
        .and_then(|(code, rest)| {
            code.parse::<u16>()
                .ok()
                .filter(|n| (100..=599).contains(n))
                .map(|n| (Some(n), rest))
        })
        .unwrap_or((None, input));
    let code = message.split(" · ").next().unwrap_or_default();
    let reason = ALL
        .iter()
        .copied()
        .find(|item| item.code == code && *item != OK)
        .unwrap_or(UNKNOWN_ERROR);
    (reason, status)
}
