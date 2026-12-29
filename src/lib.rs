use std::collections::{BTreeMap, HashSet};

use serde_json::{Map, Value, json};

pub const PLUGIN_ID: &str = "ai_antigravity";
pub const PROVIDER_KEY: &str = "antigravity";
pub const DISPLAY_NAME: &str = "Antigravity";
pub const DEFAULT_EXECUTABLE: &str = "agy";
pub const SERVICE_NAME: &str = "ai.provider.antigravity";
pub const MODULE_SERVICE_NAME: &str = "agent.module_provider.ai_antigravity";
pub const MODULE_ID: &str = "ai.antigravity";

const DYNAMIC_MCP_PLUGIN_NAME: &str = "__tasknexus_dynamic_mcp__";
const DYNAMIC_MCP_PLUGIN_DIR: &str = ".agents/plugins/__tasknexus_dynamic_mcp__";
const STDERR_TAIL_CHARS: usize = 2000;
const OPTION_DEFAULT: &str = "default";
const SKIP_PERMISSIONS_FLAG: &str = "--dangerously-skip-permissions";

const MODE_CHOICES: [&str; 4] = [OPTION_DEFAULT, "plan", "accept-edits", "auto"];
const EFFORT_CHOICES: [&str; 6] = [OPTION_DEFAULT, "low", "medium", "high", "xhigh", "max"];
const MODEL_PROVIDER_CHOICES: [&str; 2] = [OPTION_DEFAULT, "gemini"];
const SANDBOX_WILDCARD_DENY_COMMANDS: [&str; 20] = [
    "rm",
    "mv",
    "chmod",
    "chown",
    "curl",
    "wget",
    "ssh",
    "scp",
    "sudo",
    "kill",
    "pkill",
    "git push",
    "git commit",
    "git reset",
    "git checkout",
    "git clean",
    "git rebase",
    "git merge",
    "git apply",
    "git add",
];

pub fn provider_metadata() -> Value {
    json!({
        "provider": PROVIDER_KEY,
        "display_name": DISPLAY_NAME,
        "icon": "icon-[ri--planet-line]",
        "default_executable": DEFAULT_EXECUTABLE,
        "default_runner": "vpn",
        "supports_native_session": true,
        "supports_model_override": true,
        "supports_dynamic_mcp": true,
        "supported_presets": {
            "execution_mode": ["read_only", "workspace_edit", "auto"],
            "reasoning_effort": ["low", "medium", "high", "max"]
        },
        "suggested_models": [
            "gemini-4-neon-high",
            "gemini-4-carbon-high",
            "gemini-4-hydrogen-high",
            "claude-opus-5-5-high",
            "claude-sonnet-5-5-high"
        ],
        "credential_fields": [
            {
                "key": "GEMINI_API_KEY",
                "label": "Gemini API Key",
                "type": "secret",
                "placeholder": "AIza...",
                "description": "直连 Gemini Developer API 时填写（需在全局选项中将「模型提供方」设为 gemini）；留空则使用 Runner HOME 中的登录态或 ADC。"
            },
            {
                "key": "GOOGLE_GEMINI_BASE_URL",
                "label": "API Base URL",
                "type": "url",
                "placeholder": "https://generativelanguage.googleapis.com",
                "description": "使用 Gemini API Key 模式时的自定义中转或代理网关地址；留空使用官方默认地址。"
            },
            {
                "key": "AGY_ADC_AUTH",
                "label": "启用 GCP ADC 认证",
                "type": "select",
                "choices": [
                    {"value": "", "label": "关闭（默认）"},
                    {"value": "true", "label": "启用（AGY_ADC_AUTH=true）"}
                ],
                "default": "",
                "description": "无头企业环境使用 Google Cloud Application Default Credentials 时启用。"
            },
            {
                "key": "GOOGLE_CLOUD_QUOTA_PROJECT",
                "label": "GCP 配额项目 ID",
                "type": "text",
                "placeholder": "my-gcp-project-id",
                "description": "启用 ADC 认证时可选指定配额项目 ID。"
            },
            {
                "key": "GOOGLE_CLOUD_LOCATION",
                "label": "GCP 区域",
                "type": "text",
                "placeholder": "global",
                "description": "启用 ADC 认证时可选指定区域（如 global、us-central1）。"
            }
        ],
        "secret_env_keys": ["GEMINI_API_KEY"],
        "auth": {
            "modes": ["browser_oauth", "adc", "api_key"],
            "default_mode": "browser_oauth",
            "browser_login": {
                "supported": true,
                "flow": "browser_code",
                "label": "Google 账号浏览器登录",
                "description": "在 Runner 容器中运行 agy login --no-browser，打开授权链接登录后将浏览器返回的授权码粘贴回填。",
                "input_placeholder": "粘贴浏览器返回的授权码（Authorization Code）",
                "supports_status": true,
                "supports_logout": true,
                "options": []
            }
        },
        "option_fields": [
            {
                "key": "mode",
                "label": "执行模式",
                "type": "select",
                "scope": "runtime",
                "choices": [
                    {"value": OPTION_DEFAULT, "label": "默认（遵循 CLI 配置）"},
                    {"value": "plan", "label": "plan（先规划再改动）"},
                    {"value": "accept-edits", "label": "accept-edits（自动批准工作区文件编辑）"},
                    {"value": "auto", "label": "auto（自动批准编辑与安全命令，需沙箱支持）"}
                ],
                "default": OPTION_DEFAULT,
                "dangerous_values": [],
                "description": "对应 --mode，选「默认」时不传该参数。非交互模式下需要审批的操作会被拒绝。"
            },
            {
                "key": "skip_permissions",
                "label": "跳过所有权限确认",
                "type": "bool",
                "scope": "runtime",
                "default": false,
                "dangerous": true,
                "description": "对应 --dangerously-skip-permissions：自动批准包括命令执行与写文件在内的所有工具调用，只应在隔离的 Runner 中使用。"
            },
            {
                "key": "effort",
                "label": "推理强度",
                "type": "select",
                "scope": "runtime",
                "choices": [
                    {"value": OPTION_DEFAULT, "label": "默认"},
                    {"value": "low", "label": "low"},
                    {"value": "medium", "label": "medium"},
                    {"value": "high", "label": "high"},
                    {"value": "xhigh", "label": "xhigh"},
                    {"value": "max", "label": "max"}
                ],
                "default": OPTION_DEFAULT,
                "dangerous_values": [],
                "description": "对应 --effort，控制当前会话的推理强度（取决于所选模型是否支持）。"
            },
            {
                "key": "model_provider",
                "label": "模型提供方",
                "type": "select",
                "scope": "agent",
                "choices": [
                    {"value": OPTION_DEFAULT, "label": "默认（Antigravity 账号 / ADC）"},
                    {"value": "gemini", "label": "Gemini API Key 直连（--settings modelProvider=gemini）"}
                ],
                "default": OPTION_DEFAULT,
                "dangerous_values": [],
                "description": "选「Gemini API Key 直连」时按次传入 --settings '{\"modelProvider\":\"gemini\"}'，需同时配置 GEMINI_API_KEY。"
            },
            {
                "key": "sandbox",
                "label": "启用终端沙箱",
                "type": "bool",
                "scope": "runtime",
                "default": false,
                "dangerous": false,
                "description": "对应 --sandbox，限制 Agent 启动的本地命令在操作系统沙箱内运行。"
            },
            {
                "key": "allowed_commands",
                "label": "允许命令白名单",
                "type": "string",
                "scope": "runtime",
                "default": "",
                "dangerous": false,
                "description": "逗号分隔的允许命令前缀（如 python3,rg,grep,git log），或配合「启用终端沙箱」填写 * 放行沙箱内只读分析命令（自动拒绝写文件与破坏性命令）。"
            },
            {
                "key": "disable_slash_commands",
                "label": "禁用斜杠命令展开",
                "type": "bool",
                "scope": "runtime",
                "default": false,
                "dangerous": false,
                "description": "对应 --disable-slash-commands，避免以 / 开头的提示词被解析为 CLI 斜杠命令或 Skill。"
            }
        ]
    })
}

pub fn module_catalog_entries(cli_version: &str) -> Value {
    json!([
        {
            "id": MODULE_ID,
            "name": DISPLAY_NAME,
            "kind": "tool",
            "source_type": "offline",
            "default_version": cli_version.trim(),
            "bins": { DEFAULT_EXECUTABLE: DEFAULT_EXECUTABLE },
            "check": [DEFAULT_EXECUTABLE, "--version"]
        }
    ])
}

pub fn module_specs_for_agent(agent: &Value, cli_version: &str) -> Result<Value, String> {
    let features = agent
        .get("features")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .any(|feature| feature == "ai")
        })
        .unwrap_or(false);
    if !features {
        return Ok(json!([]));
    }
    let trimmed = cli_version.trim();
    validate_cli_version(trimmed)?;
    if trimmed.is_empty() {
        return Ok(json!([]));
    }
    Ok(json!([
        {
            "id": MODULE_ID,
            "kind": "tool",
            "version": trimmed,
            "requires": [],
            "bins": { DEFAULT_EXECUTABLE: DEFAULT_EXECUTABLE },
            "entry": [],
            "check": [DEFAULT_EXECUTABLE, "--version"]
        }
    ]))
}

pub fn validate_session_id(session_id: &str) -> Result<(), String> {
    let trimmed = session_id.trim();
    if trimmed.is_empty() || !is_valid_identifier(trimmed) {
        return Err(format!("不合法的 Antigravity 会话 ID：{trimmed}"));
    }
    Ok(())
}

pub fn validate_cli_version(version: &str) -> Result<(), String> {
    let trimmed = version.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.len() > 64 {
        return Err("CLI 版本号长度超过 64 字符限制。".to_string());
    }
    let first = trimmed.chars().next().unwrap();
    if !first.is_ascii_alphanumeric() {
        return Err(format!("CLI 版本号格式无效：{trimmed}"));
    }
    if !trimmed.chars().all(|character| {
        character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '+' | '-')
    }) {
        return Err(format!("CLI 版本号格式无效：{trimmed}"));
    }
    Ok(())
}

fn is_valid_identifier(value: &str) -> bool {
    if value.is_empty() || value.len() > 128 {
        return false;
    }
    let mut characters = value.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    characters.all(|character| {
        character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | ':' | '/' | '-')
    })
}

fn validate_identifier(value: &str, label: &str) -> Result<String, String> {
    if !value.is_empty() && !is_valid_identifier(value) {
        return Err(format!("不合法的 Antigravity {label}：{value}"));
    }
    Ok(value.to_string())
}

fn is_valid_command_prefix(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    value.split(' ').all(|segment| {
        !segment.is_empty()
            && segment.chars().all(|character| {
                character.is_ascii_alphanumeric()
                    || matches!(character, '.' | '_' | '/' | '@' | ':' | '+' | '-')
            })
    })
}

fn value_as_trimmed_string(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.trim().to_string(),
        Some(other) => other.to_string().trim().to_string(),
    }
}

fn value_as_raw_string(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    }
}

fn parse_string_list(value: Option<&Value>, field_name: &str) -> Result<Vec<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(text)) if text.is_empty() => Ok(Vec::new()),
        Some(Value::Array(items)) => Ok(items
            .iter()
            .map(|item| value_as_raw_string(Some(item)))
            .collect()),
        _ => Err(format!("{field_name} 必须是字符串列表。")),
    }
}

fn select_option(
    options: &Map<String, Value>,
    key: &str,
    choices: &[&str],
    label: &str,
) -> Result<String, String> {
    let raw = value_as_trimmed_string(options.get(key));
    let selected = if raw.is_empty() {
        OPTION_DEFAULT.to_string()
    } else {
        raw
    };
    if !choices.iter().any(|choice| *choice == selected) {
        return Err(format!("不支持的 Antigravity {label}：{selected}"));
    }
    Ok(selected)
}

fn parse_bool_option(value: Option<&Value>, field_name: &str) -> Result<bool, String> {
    match value {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(Value::Number(number)) => match number.as_i64() {
            Some(0) => Ok(false),
            Some(1) => Ok(true),
            _ => Err(format!("选项 {field_name} 必须是布尔值。")),
        },
        Some(Value::String(text)) => match text.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "" | "0" | "false" | "no" | "off" => Ok(false),
            _ => Err(format!("选项 {field_name} 必须是布尔值。")),
        },
        _ => Err(format!("选项 {field_name} 必须是布尔值。")),
    }
}

fn parse_allowed_commands(value: Option<&Value>, sandbox: bool) -> Result<Vec<String>, String> {
    let raw_items: Vec<String> = match value {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::String(text)) if text.is_empty() => return Ok(Vec::new()),
        Some(Value::String(text)) => text.split(',').map(str::to_string).collect(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| value_as_raw_string(Some(item)))
            .collect(),
        _ => return Err("allowed_commands 必须是逗号分隔字符串或字符串列表。".to_string()),
    };
    let mut commands = Vec::new();
    for raw_item in raw_items {
        if raw_item.contains('\n') || raw_item.contains('\r') {
            return Err(format!("不合法的允许命令前缀（禁止换行符）：{raw_item:?}"));
        }
        let cleaned = raw_item
            .split_whitespace()
            .collect::<Vec<&str>>()
            .join(" ");
        if cleaned.is_empty() {
            continue;
        }
        if cleaned == "*" {
            if !sandbox {
                return Err(
                    "仅在启用终端沙箱（sandbox=true）时允许将 allowed_commands 设为 *。"
                        .to_string(),
                );
            }
            if !commands.iter().any(|existing| existing == "*") {
                commands.push("*".to_string());
            }
            continue;
        }
        if !is_valid_command_prefix(&cleaned) {
            return Err(format!(
                "不合法的允许命令前缀（禁止通配符或特殊字符）：{cleaned}"
            ));
        }
        if !commands.iter().any(|existing| existing == &cleaned) {
            commands.push(cleaned);
        }
    }
    Ok(commands)
}

fn int_or_none(value: Option<&Value>) -> Option<i64> {
    match value {
        Some(Value::Number(number)) => {
            if let Some(integer) = number.as_i64() {
                Some(integer)
            } else {
                number.as_f64().map(|floating| floating as i64)
            }
        }
        _ => None,
    }
}

fn stringify_value(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn tail_chars(text: &str, limit: usize) -> String {
    let stripped = text.trim();
    let count = stripped.chars().count();
    if count <= limit {
        return stripped.to_string();
    }
    stripped.chars().skip(count - limit).collect()
}

fn head_chars(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

fn strip_ansi(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == 0x1B {
            if index + 1 < bytes.len() {
                let next = bytes[index + 1];
                if next == b'[' {
                    index += 2;
                    while index < bytes.len() && (0x30..=0x3F).contains(&bytes[index]) {
                        index += 1;
                    }
                    while index < bytes.len() && (0x20..=0x2F).contains(&bytes[index]) {
                        index += 1;
                    }
                    if index < bytes.len() && (0x40..=0x7E).contains(&bytes[index]) {
                        index += 1;
                    }
                    continue;
                } else if next == b']' {
                    index += 2;
                    while index < bytes.len() {
                        if bytes[index] == 0x07 {
                            index += 1;
                            break;
                        }
                        if bytes[index] == 0x1B
                            && index + 1 < bytes.len()
                            && bytes[index + 1] == b'\\'
                        {
                            index += 2;
                            break;
                        }
                        index += 1;
                    }
                    continue;
                } else if (0x40..=0x5A).contains(&next) || (0x5C..=0x5F).contains(&next) {
                    index += 2;
                    continue;
                }
            }
        }
        output.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&output).into_owned()
}

fn extract_https_urls(text: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut offset = 0;
    while let Some(found) = text[offset..].find("https://") {
        let start = offset + found;
        let mut end = start + "https://".len();
        for (relative, character) in text[end..].char_indices() {
            if character.is_whitespace()
                || matches!(character, '<' | '>' | '"' | '\'' | '`')
                || (character as u32) < 0x20
            {
                break;
            }
            end = start + "https://".len() + relative + character.len_utf8();
        }
        let candidate = text[start..end].trim_end_matches(|character| {
            matches!(
                character,
                '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '\'' | '"'
            )
        });
        if candidate.len() > "https://".len() {
            urls.push(candidate.to_string());
        }
        offset = end;
    }
    urls
}

fn extract_email(text: &str) -> String {
    let bytes = text.as_bytes();
    for index in 0..bytes.len() {
        if bytes[index] != b'@' {
            continue;
        }
        let mut left = index;
        while left > 0 {
            let byte = bytes[left - 1];
            if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'%' | b'+' | b'-') {
                left -= 1;
            } else {
                break;
            }
        }
        if left == index {
            continue;
        }
        let mut right = index + 1;
        while right < bytes.len() {
            let byte = bytes[right];
            if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-') {
                right += 1;
            } else {
                break;
            }
        }
        let domain = text[index + 1..right].trim_end_matches('.');
        if let Some((_, top_level_domain)) = domain.rsplit_once('.') {
            if top_level_domain.len() >= 2
                && top_level_domain
                    .bytes()
                    .all(|byte| byte.is_ascii_alphabetic())
            {
                return format!("{}@{}", &text[left..index], domain);
            }
        }
    }
    String::new()
}

fn url_encode_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{:02X}", byte));
        }
    }
    encoded
}

pub fn resolve_presets(presets: &Value) -> Value {
    let source = presets
        .get("presets")
        .filter(|value| value.is_object())
        .unwrap_or(presets);
    let mut resolved = Map::new();
    let execution_mode = value_as_trimmed_string(source.get("execution_mode"));
    match execution_mode.as_str() {
        "read_only" => {
            resolved.insert("mode".to_string(), json!("plan"));
            resolved.insert("skip_permissions".to_string(), json!(false));
        }
        "workspace_edit" => {
            resolved.insert("mode".to_string(), json!("accept-edits"));
            resolved.insert("skip_permissions".to_string(), json!(false));
        }
        "auto" => {
            resolved.insert("skip_permissions".to_string(), json!(true));
        }
        _ => {}
    }
    let reasoning_effort = value_as_trimmed_string(source.get("reasoning_effort"));
    if matches!(
        reasoning_effort.as_str(),
        "low" | "medium" | "high" | "max"
    ) {
        resolved.insert("effort".to_string(), json!(reasoning_effort));
    }
    Value::Object(resolved)
}

pub fn build_version_command(executable: Option<&str>) -> Vec<String> {
    let program = executable
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_EXECUTABLE);
    vec![program.to_string(), "--version".to_string()]
}

pub fn build_auth_login_command(executable: Option<&str>) -> Value {
    let program = executable
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_EXECUTABLE);
    json!({
        "argv": [program, "login", "--no-browser"],
        "use_pty": true,
        "flow": "browser_code"
    })
}

pub fn parse_auth_output(output: &str) -> Value {
    let cleaned = strip_ansi(output);
    if cleaned.contains("unexpected argument \"login\"") {
        return json!({
            "auth_url": "",
            "user_code": "",
            "needs_input": false,
            "input_prompt": "",
            "hint": "当前 Runner 中的 Antigravity CLI 版本过旧，不支持 agy login 子命令，请重建并升级 Runner 镜像中的 agy 版本。"
        });
    }
    let mut auth_url = String::new();
    for url in extract_https_urls(&cleaned) {
        if url.contains("accounts.google.com")
            || url.contains("antigravity.google")
            || auth_url.is_empty()
        {
            auth_url = url.clone();
            if url.contains("accounts.google.com") {
                break;
            }
        }
    }
    let lowered = cleaned.to_ascii_lowercase();
    let needs_input = [
        "authorization code",
        "enter code",
        "paste",
        "verification code",
        "enter the code",
    ]
    .iter()
    .any(|token| lowered.contains(token))
        || !auth_url.is_empty();
    json!({
        "auth_url": auth_url,
        "user_code": "",
        "needs_input": needs_input,
        "input_prompt": "完成 Google 浏览器授权后，将页面显示的授权码粘贴到下方并提交。",
        "hint": ""
    })
}

pub fn build_auth_status_command(executable: Option<&str>) -> Vec<String> {
    let program = executable
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_EXECUTABLE);
    vec![
        program.to_string(),
        "login".to_string(),
        "--status".to_string(),
    ]
}

pub fn parse_auth_status(return_code: i64, stdout: &str, stderr: &str) -> Value {
    let combined = strip_ansi(&format!("{stdout}\n{stderr}"))
        .trim()
        .to_string();
    if combined.contains("unexpected argument \"login\"") {
        return json!({
            "logged_in": false,
            "auth_method": "unknown",
            "account": "",
            "detail": "",
            "error": "当前 Runner 中的 Antigravity CLI 版本过旧，不支持 agy login --status，请升级 Runner 镜像中的 agy 版本。"
        });
    }
    let account = extract_email(&combined);
    let detail = head_chars(&combined, 300);
    if return_code == 0 {
        let auth_method = if combined.to_ascii_lowercase().contains("adc") {
            "adc"
        } else {
            "browser_oauth"
        };
        return json!({
            "logged_in": true,
            "auth_method": auth_method,
            "account": account,
            "detail": detail,
            "error": ""
        });
    }
    json!({
        "logged_in": false,
        "auth_method": "none",
        "account": "",
        "detail": detail,
        "error": ""
    })
}

pub fn build_auth_logout_command(executable: Option<&str>) -> Vec<String> {
    let program = executable
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_EXECUTABLE);
    vec![program.to_string(), "logout".to_string()]
}

pub fn build_list_models_command(executable: Option<&str>) -> Vec<String> {
    let program = executable
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_EXECUTABLE);
    vec![program.to_string(), "models".to_string()]
}

pub fn parse_models_output(stdout: &str) -> Vec<String> {
    let cleaned = strip_ansi(stdout);
    let mut models = Vec::new();
    let mut seen = HashSet::new();
    for raw_line in cleaned.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.ends_with(':')
            || line.ends_with("...")
            || line.to_ascii_lowercase().starts_with("fetching ")
        {
            continue;
        }
        let first_segment = line.split('\t').next().unwrap_or("");
        let token = first_segment.split_whitespace().next().unwrap_or("").trim();
        let lowered = token.to_ascii_lowercase();
        if is_valid_identifier(token)
            && !matches!(lowered.as_str(), "available" | "models" | "model" | "name")
            && seen.insert(token.to_string())
        {
            models.push(token.to_string());
        }
    }
    models
}

pub fn build_list_models_http_request(payload: &Value) -> Result<Option<Value>, String> {
    let empty_map = Map::new();
    let options = match payload.get("options") {
        None | Some(Value::Null) => &empty_map,
        Some(Value::Object(map)) => map,
        _ => return Err("options 必须是对象。".to_string()),
    };
    let model_provider = select_option(
        options,
        "model_provider",
        &MODEL_PROVIDER_CHOICES,
        "模型提供方",
    )?;
    if model_provider != "gemini" {
        return Ok(None);
    }
    let env = payload
        .get("env")
        .and_then(Value::as_object)
        .unwrap_or(&empty_map);
    let api_key = value_as_trimmed_string(env.get("GEMINI_API_KEY"));
    if api_key.is_empty() {
        return Err("未配置 GEMINI_API_KEY，无法从 Gemini 接口拉取模型列表。".to_string());
    }
    let raw_base = value_as_trimmed_string(env.get("GOOGLE_GEMINI_BASE_URL"));
    let base_url = if raw_base.is_empty() {
        "https://generativelanguage.googleapis.com".to_string()
    } else {
        raw_base.trim_end_matches('/').to_string()
    };
    let query = format!("key={}", url_encode_component(&api_key));
    let url = if base_url.ends_with("/v1") || base_url.ends_with("/v1beta") {
        format!("{base_url}/models?{query}")
    } else {
        format!("{base_url}/v1beta/models?{query}")
    };
    Ok(Some(json!({
        "url": url,
        "headers": {
            "Accept": "application/json"
        },
        "timeout_seconds": 15
    })))
}

pub fn parse_models_http_response(body: &str) -> Vec<String> {
    let Ok(parsed) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let items = if let Some(array) = parsed.get("models").and_then(Value::as_array) {
        array
    } else if let Some(array) = parsed.as_array() {
        array
    } else {
        return Vec::new();
    };
    let mut models = Vec::new();
    let mut seen = HashSet::new();
    for item in items {
        let Some(object) = item.as_object() else {
            continue;
        };
        if let Some(methods) = object
            .get("supportedGenerationMethods")
            .and_then(Value::as_array)
        {
            if !methods
                .iter()
                .any(|method| method.as_str() == Some("generateContent"))
            {
                continue;
            }
        }
        let raw_name = value_as_trimmed_string(object.get("name").or_else(|| object.get("id")));
        let name = raw_name
            .strip_prefix("models/")
            .unwrap_or(&raw_name)
            .to_string();
        if !name.is_empty() && seen.insert(name.clone()) {
            models.push(name);
        }
    }
    models
}

pub fn build_command(request: &Value) -> Result<Value, String> {
    let prompt = value_as_raw_string(request.get("prompt"));
    let raw_executable = value_as_trimmed_string(request.get("executable"));
    let executable = if raw_executable.is_empty() {
        DEFAULT_EXECUTABLE.to_string()
    } else {
        raw_executable
    };
    let model = validate_identifier(&value_as_trimmed_string(request.get("model")), "模型名称")?;
    let raw_session = value_as_trimmed_string(request.get("native_session_id"));
    let session_source = if raw_session.is_empty() {
        value_as_trimmed_string(request.get("session_id"))
    } else {
        raw_session
    };
    let session_id = validate_identifier(&session_source, "会话 ID")?;
    let extra_args = parse_string_list(request.get("extra_args"), "extra_args")?;

    let mut merged_options = Map::new();
    if let Value::Object(preset_options) = resolve_presets(request) {
        for (key, value) in preset_options {
            merged_options.insert(key, value);
        }
    }
    match request.get("options") {
        None | Some(Value::Null) => {}
        Some(Value::Object(explicit)) => {
            for (key, value) in explicit {
                merged_options.insert(key.clone(), value.clone());
            }
        }
        _ => return Err("options 必须是对象。".to_string()),
    }

    let mode = select_option(&merged_options, "mode", &MODE_CHOICES, "执行模式")?;
    let effort = select_option(&merged_options, "effort", &EFFORT_CHOICES, "推理强度")?;
    let model_provider = select_option(
        &merged_options,
        "model_provider",
        &MODEL_PROVIDER_CHOICES,
        "模型提供方",
    )?;
    let skip_permissions = parse_bool_option(merged_options.get("skip_permissions"), "skip_permissions")?;
    let sandbox = parse_bool_option(merged_options.get("sandbox"), "sandbox")?;
    let disable_slash_commands = parse_bool_option(
        merged_options.get("disable_slash_commands"),
        "disable_slash_commands",
    )?;
    let allowed_commands = parse_allowed_commands(merged_options.get("allowed_commands"), sandbox)?;

    let mut temp_files: Vec<Value> = Vec::new();
    let mut session_settings = Map::new();
    let mut allow_rules: Vec<String> = Vec::new();
    let mut deny_rules: Vec<String> = Vec::new();

    if let Some(servers) = request.get("mcp_servers").and_then(Value::as_array) {
        if !servers.is_empty() {
            let mut mcp_payload = Map::new();
            for server in servers {
                let Some(server_object) = server.as_object() else {
                    return Err("mcp_servers 中的元素必须是对象。".to_string());
                };
                let server_name = value_as_raw_string(server_object.get("name"));
                let server_url = value_as_raw_string(server_object.get("url"));
                let mut entry = Map::new();
                entry.insert("serverUrl".to_string(), json!(server_url));
                entry.insert("disabled".to_string(), json!(false));
                if let Some(headers) = server_object.get("headers").and_then(Value::as_object) {
                    if !headers.is_empty() {
                        let mut normalized_headers = Map::new();
                        for (header_key, header_value) in headers {
                            normalized_headers.insert(
                                header_key.clone(),
                                json!(value_as_raw_string(Some(header_value))),
                            );
                        }
                        entry.insert("headers".to_string(), Value::Object(normalized_headers));
                    }
                }
                mcp_payload.insert(server_name.clone(), Value::Object(entry));
                allow_rules.push(format!("mcp({DYNAMIC_MCP_PLUGIN_NAME}_{server_name}/*)"));
                allow_rules.push(format!("mcp({server_name}/*)"));
            }
            let plugin_relative_path = format!("{DYNAMIC_MCP_PLUGIN_DIR}/plugin.json");
            let mcp_relative_path = format!("{DYNAMIC_MCP_PLUGIN_DIR}/mcp_config.json");
            temp_files.push(json!({
                "rel_path": plugin_relative_path,
                "path": plugin_relative_path,
                "content": serde_json::to_string(&json!({ "name": DYNAMIC_MCP_PLUGIN_NAME }))
                    .unwrap_or_default(),
                "mode": "0600",
                "scope": "workspace"
            }));
            temp_files.push(json!({
                "rel_path": mcp_relative_path,
                "path": mcp_relative_path,
                "content": serde_json::to_string(&json!({ "mcpServers": Value::Object(mcp_payload) }))
                    .unwrap_or_default(),
                "mode": "0600",
                "scope": "workspace"
            }));
        }
    }

    for command_prefix in &allowed_commands {
        allow_rules.push(format!("command({command_prefix})"));
    }
    if !skip_permissions && !allowed_commands.is_empty() {
        if mode == "plan" {
            deny_rules.push("write_file(*)".to_string());
        }
        if allowed_commands.iter().any(|command| command == "*") {
            for denied_command in SANDBOX_WILDCARD_DENY_COMMANDS {
                deny_rules.push(format!("command({denied_command})"));
            }
        }
    }
    if !allow_rules.is_empty() || !deny_rules.is_empty() {
        let mut permissions_settings = Map::new();
        if !allow_rules.is_empty() {
            permissions_settings.insert("allow".to_string(), json!(allow_rules));
        }
        if !deny_rules.is_empty() {
            permissions_settings.insert("deny".to_string(), json!(deny_rules));
        }
        session_settings.insert(
            "permissions".to_string(),
            Value::Object(permissions_settings),
        );
    }
    if model_provider == "gemini" {
        session_settings.insert("modelProvider".to_string(), json!("gemini"));
    }

    let mut argv = vec![
        executable.clone(),
        "--input-format".to_string(),
        "stream-json".to_string(),
        "--output-format".to_string(),
        "stream-json".to_string(),
    ];
    if !model.is_empty() {
        argv.push("--model".to_string());
        argv.push(model);
    }
    if effort != OPTION_DEFAULT {
        argv.push("--effort".to_string());
        argv.push(effort);
    }
    if !session_id.is_empty() {
        argv.push("--conversation".to_string());
        argv.push(session_id);
    }
    if mode != OPTION_DEFAULT {
        argv.push("--mode".to_string());
        argv.push(mode);
    }
    if skip_permissions {
        argv.push(SKIP_PERMISSIONS_FLAG.to_string());
    }
    if sandbox {
        argv.push("--sandbox".to_string());
    }
    if disable_slash_commands {
        argv.push("--disable-slash-commands".to_string());
    }
    if !session_settings.is_empty() {
        let encoded_settings = serde_json::to_string(&Value::Object(session_settings))
            .map_err(|error| format!("序列化 Antigravity 设置失败：{error}"))?;
        argv.push("--settings".to_string());
        argv.push(encoded_settings);
    }
    argv.extend(extra_args);

    let mut env = BTreeMap::new();
    if let Some(caller_env) = request.get("extra_env").and_then(Value::as_object) {
        for (env_key, env_value) in caller_env {
            env.insert(env_key.clone(), value_as_raw_string(Some(env_value)));
        }
    }

    let stdin_payload = format!(
        "{}\n",
        serde_json::to_string(&json!({
            "event": "user",
            "message": { "content": prompt }
        }))
        .unwrap_or_default()
    );
    let args: Vec<String> = argv.iter().skip(1).cloned().collect();

    Ok(json!({
        "argv": argv,
        "program": executable,
        "args": args,
        "stdin": stdin_payload,
        "stdin_payload": stdin_payload,
        "env": env,
        "extra_env": env,
        "temp_files": temp_files
    }))
}

pub fn create_parse_state() -> Value {
    json!({
        "session_id": "",
        "error_emitted": false,
        "emitted_errors": [],
        "started_tool_ids": [],
        "finished_tool_ids": [],
        "text_emitted": false,
        "last_text_step": null,
        "tool_since_text": false,
        "thought_emitted": false,
        "last_thought_step": null,
        "tool_since_thought": false,
        "usage": {},
        "last_error": ""
    })
}

fn ensure_parse_state(raw_state: Option<&Value>) -> Map<String, Value> {
    let mut state = create_parse_state().as_object().cloned().unwrap();
    if let Some(Value::Object(provided)) = raw_state {
        for (key, value) in provided {
            state.insert(key.clone(), value.clone());
        }
    }
    state
}

fn emit_session_event(
    conversation_id: Option<&Value>,
    state: &mut Map<String, Value>,
) -> Vec<Value> {
    let value = value_as_trimmed_string(conversation_id);
    let existing = state
        .get("session_id")
        .and_then(Value::as_str)
        .unwrap_or("");
    if value.is_empty() || !existing.is_empty() {
        return Vec::new();
    }
    state.insert("session_id".to_string(), json!(value));
    vec![json!({ "type": "session", "native_session_id": value })]
}

fn emit_error_event(message: String, state: &mut Map<String, Value>) -> Vec<Value> {
    let already = state
        .get("emitted_errors")
        .and_then(Value::as_array)
        .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(message.as_str())));
    if already {
        return Vec::new();
    }
    state
        .entry("emitted_errors".to_string())
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .unwrap()
        .push(json!(message));
    state.insert("error_emitted".to_string(), json!(true));
    state.insert("last_error".to_string(), json!(message));
    vec![json!({ "type": "error", "message": message })]
}

fn emit_chunk(
    text: &str,
    step_index: Option<&Value>,
    state: &mut Map<String, Value>,
    thinking: bool,
) -> Value {
    let prefix = if thinking { "thought" } else { "text" };
    let emitted_key = format!("{prefix}_emitted");
    let tool_key = format!("tool_since_{prefix}");
    let last_step_key = format!("last_{prefix}_step");

    let already_emitted = state
        .get(&emitted_key)
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let tool_since = state
        .get(&tool_key)
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let last_step = state.get(&last_step_key).filter(|value| !value.is_null());
    let current_step = step_index.filter(|value| !value.is_null());
    let step_changed = match (current_step, last_step) {
        (Some(current), Some(previous)) => current != previous,
        _ => false,
    };
    let separate = already_emitted && (tool_since || step_changed);

    state.insert(emitted_key, json!(true));
    state.insert(tool_key, json!(false));
    if let Some(current) = current_step {
        state.insert(last_step_key, current.clone());
    }
    let output_text = if separate {
        format!("\n\n{text}")
    } else {
        text.to_string()
    };
    json!({
        "type": if thinking { "thought" } else { "delta" },
        "text": output_text
    })
}

fn handle_tool_step(step: &Map<String, Value>, state: &mut Map<String, Value>) -> Vec<Value> {
    let empty_map = Map::new();
    let tool_info = step
        .get("tool_info")
        .and_then(Value::as_object)
        .unwrap_or(&empty_map);
    let step_index = step.get("step_index").filter(|value| !value.is_null());
    let mut tool_id = value_as_trimmed_string(tool_info.get("id"));
    if tool_id.is_empty() {
        tool_id = value_as_trimmed_string(tool_info.get("call_id"));
    }
    if tool_id.is_empty() {
        if let Some(index_value) = step_index {
            tool_id = format!("step-{}", value_as_raw_string(Some(index_value)));
        }
    }
    if tool_id.is_empty() {
        return Vec::new();
    }
    state.insert("tool_since_text".to_string(), json!(true));
    state.insert("tool_since_thought".to_string(), json!(true));
    let raw_name = value_as_trimmed_string(tool_info.get("name"));
    let fallback_name = value_as_trimmed_string(step.get("tool_name"));
    let tool_name = if !raw_name.is_empty() {
        raw_name
    } else if !fallback_name.is_empty() {
        fallback_name
    } else {
        "tool".to_string()
    };
    let parameters = tool_info
        .get("parameters")
        .filter(|value| !value.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));

    let mut events = Vec::new();
    let started_already = state
        .get("started_tool_ids")
        .and_then(Value::as_array)
        .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(tool_id.as_str())));
    if !started_already {
        state
            .entry("started_tool_ids".to_string())
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .unwrap()
            .push(json!(tool_id));
        events.push(json!({
            "type": "tool_call",
            "id": tool_id,
            "name": tool_name,
            "input": parameters
        }));
    }

    let step_state = value_as_trimmed_string(step.get("state")).to_ascii_uppercase();
    let error_info = tool_info.get("error").filter(|value| !value.is_null());
    let has_result =
        step_state == "DONE" || tool_info.contains_key("output") || error_info.is_some();
    let finished_already = state
        .get("finished_tool_ids")
        .and_then(Value::as_array)
        .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(tool_id.as_str())));
    if has_result && !finished_already {
        state
            .entry("finished_tool_ids".to_string())
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .unwrap()
            .push(json!(tool_id));
        let mut output_text = stringify_value(tool_info.get("output"));
        let is_error = error_info.is_some();
        if let Some(error_value) = error_info {
            let detail = if let Some(error_object) = error_value.as_object() {
                let error_type = value_as_trimmed_string(error_object.get("type"));
                let error_message = value_as_trimmed_string(error_object.get("message"));
                if !error_type.is_empty() && !error_message.is_empty() {
                    format!("{error_type}: {error_message}")
                } else if !error_message.is_empty() {
                    error_message
                } else {
                    error_type
                }
            } else {
                stringify_value(Some(error_value))
            };
            if !detail.is_empty() && !output_text.contains(&detail) {
                if output_text.is_empty() {
                    output_text = detail;
                } else {
                    output_text = format!("{output_text}\n{detail}");
                }
            }
        }
        events.push(json!({
            "type": "tool_result",
            "id": tool_id,
            "output": output_text,
            "is_error": is_error
        }));
    }
    events
}

fn handle_subagent_step(step: &Map<String, Value>, state: &mut Map<String, Value>) -> Vec<Value> {
    let Some(subagent_info) = step.get("subagent_info").filter(|value| value.is_object()) else {
        return Vec::new();
    };
    let Some(step_index) = step.get("step_index").filter(|value| !value.is_null()) else {
        return Vec::new();
    };
    let tool_id = format!("subagent-{}", value_as_raw_string(Some(step_index)));
    state.insert("tool_since_text".to_string(), json!(true));
    state.insert("tool_since_thought".to_string(), json!(true));
    let raw_name = value_as_trimmed_string(step.get("tool_name"));
    let tool_name = if raw_name.is_empty() {
        "subagent".to_string()
    } else {
        raw_name
    };
    let mut events = Vec::new();
    let started_already = state
        .get("started_tool_ids")
        .and_then(Value::as_array)
        .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(tool_id.as_str())));
    if !started_already {
        state
            .entry("started_tool_ids".to_string())
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .unwrap()
            .push(json!(tool_id));
        events.push(json!({
            "type": "tool_call",
            "id": tool_id,
            "name": tool_name,
            "input": subagent_info.clone()
        }));
    }
    let finished_already = state
        .get("finished_tool_ids")
        .and_then(Value::as_array)
        .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(tool_id.as_str())));
    if value_as_trimmed_string(step.get("state")).eq_ignore_ascii_case("DONE") && !finished_already
    {
        state
            .entry("finished_tool_ids".to_string())
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .unwrap()
            .push(json!(tool_id));
        events.push(json!({
            "type": "tool_result",
            "id": tool_id,
            "output": stringify_value(Some(subagent_info)),
            "is_error": false
        }));
    }
    events
}

fn handle_step_update(raw_step: Option<&Value>, state: &mut Map<String, Value>) -> Vec<Value> {
    let Some(step) = raw_step.and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut events = emit_session_event(step.get("conversation_id"), state);
    let step_type = value_as_raw_string(step.get("step_type"));
    let step_index = step.get("step_index");
    if step_type == "agent_response" {
        let thought_delta = step
            .get("thinking_delta")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .or_else(|| {
                step.get("thought_delta")
                    .and_then(Value::as_str)
                    .filter(|text| !text.is_empty())
            });
        if let Some(thought) = thought_delta {
            events.push(emit_chunk(thought, step_index, state, true));
        }
        if let Some(text) = step
            .get("text_delta")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
        {
            events.push(emit_chunk(text, step_index, state, false));
        }
        return events;
    }
    if step_type == "tool" || step.get("tool_info").is_some_and(Value::is_object) {
        events.extend(handle_tool_step(step, state));
        return events;
    }
    if step.get("subagent_info").is_some_and(Value::is_object) {
        events.extend(handle_subagent_step(step, state));
    }
    events
}

fn build_usage_event(result_payload: &Map<String, Value>) -> Option<Value> {
    let empty_map = Map::new();
    let usage = result_payload
        .get("usage")
        .and_then(Value::as_object)
        .unwrap_or(&empty_map);
    let mut fields = Map::new();
    let uncached_input = int_or_none(usage.get("input_tokens"));
    let cache_read = int_or_none(usage.get("cache_read_tokens"));
    let output_tokens = int_or_none(usage.get("output_tokens"));
    if uncached_input.is_some() || cache_read.is_some() {
        let total_input = uncached_input.unwrap_or(0) + cache_read.unwrap_or(0);
        if total_input > 0 || uncached_input.unwrap_or(0) > 0 {
            fields.insert("input_tokens".to_string(), json!(total_input));
        }
    }
    if let Some(output) = output_tokens {
        if output > 0 || fields.contains_key("input_tokens") {
            fields.insert("output_tokens".to_string(), json!(output));
        }
    }
    if let Some(cached) = cache_read {
        if cached > 0 || fields.contains_key("input_tokens") {
            fields.insert("cache_read_tokens".to_string(), json!(cached));
        }
    }
    if let Some(duration_seconds) = result_payload
        .get("duration_seconds")
        .and_then(Value::as_f64)
    {
        if duration_seconds > 0.0 {
            fields.insert(
                "duration_ms".to_string(),
                json!((duration_seconds * 1000.0).round() as i64),
            );
        }
    }
    if fields.is_empty() {
        return None;
    }
    let mut event = Map::new();
    event.insert("type".to_string(), json!("usage"));
    for (key, value) in fields {
        event.insert(key, value);
    }
    Some(Value::Object(event))
}

fn handle_result(raw_result: Option<&Value>, state: &mut Map<String, Value>) -> Vec<Value> {
    let Some(result_payload) = raw_result.and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut events = emit_session_event(result_payload.get("conversation_id"), state);
    let status_text = value_as_trimmed_string(result_payload.get("status")).to_ascii_uppercase();
    if !status_text.is_empty() && status_text != "SUCCESS" {
        let raw_error = value_as_trimmed_string(result_payload.get("error"));
        let error_message = if raw_error.is_empty() {
            format!("{DISPLAY_NAME} 运行未成功结束（status={status_text}）。")
        } else {
            raw_error
        };
        events.extend(emit_error_event(error_message, state));
    } else if let Some(response_text) = result_payload
        .get("response")
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
    {
        events.push(json!({ "type": "message", "text": response_text }));
    } else if !state
        .get("text_emitted")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        if let Some(denied_actions) = result_payload
            .get("denied_actions")
            .and_then(Value::as_array)
        {
            if !denied_actions.is_empty() {
                let denied_names: Vec<String> = denied_actions
                    .iter()
                    .filter_map(Value::as_object)
                    .map(|item| {
                        let display = value_as_trimmed_string(item.get("display_name"));
                        if display.is_empty() {
                            value_as_trimmed_string(item.get("action"))
                        } else {
                            display
                        }
                    })
                    .filter(|name| !name.is_empty())
                    .collect();
                let denied_text = if denied_names.is_empty() {
                    "unknown".to_string()
                } else {
                    denied_names.join("、")
                };
                events.extend(emit_error_event(
                    format!(
                        "{DISPLAY_NAME} 所需工具权限被非交互模式拒绝（{denied_text}），未产生输出。"
                    ),
                    state,
                ));
            }
        }
    }
    if let Some(usage_event) = build_usage_event(result_payload) {
        if let Some(usage_object) = usage_event.as_object() {
            let mut stored_usage = Map::new();
            for (key, value) in usage_object {
                if key != "type" {
                    stored_usage.insert(key.clone(), value.clone());
                }
            }
            state.insert("usage".to_string(), Value::Object(stored_usage));
        }
        events.push(usage_event);
    }
    events
}

pub fn parse_stdout_line(line: &str, raw_state: Option<&Value>) -> (Vec<Value>, Value) {
    let mut state = ensure_parse_state(raw_state);
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return (Vec::new(), Value::Object(state));
    }
    let Ok(Value::Object(payload)) = serde_json::from_str::<Value>(trimmed) else {
        return (Vec::new(), Value::Object(state));
    };
    let events = match payload.get("event").and_then(Value::as_str) {
        Some("init") => emit_session_event(payload.get("conversation_id"), &mut state),
        Some("step_update") => handle_step_update(payload.get("step_update"), &mut state),
        Some("result") => handle_result(payload.get("result"), &mut state),
        _ => Vec::new(),
    };
    (events, Value::Object(state))
}

pub fn finalize_stream(return_code: i64, stderr_text: &str, raw_state: Option<&Value>) -> Value {
    let mut state = ensure_parse_state(raw_state);
    let mut events = Vec::new();
    let error_emitted = state
        .get("error_emitted")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if return_code != 0 && !error_emitted {
        let tail = tail_chars(stderr_text, STDERR_TAIL_CHARS);
        let message = if tail.is_empty() {
            format!("{DISPLAY_NAME} 进程异常退出（退出码 {return_code}）。")
        } else {
            tail
        };
        state.insert("error_emitted".to_string(), json!(true));
        state.insert("last_error".to_string(), json!(message));
        events.push(json!({ "type": "error", "message": message }));
    }
    let native_session_id = value_as_raw_string(state.get("session_id"));
    let usage = state.get("usage").cloned().unwrap_or_else(|| json!({}));
    let error_summary = value_as_raw_string(state.get("last_error"));
    json!({
        "events": events,
        "state": Value::Object(state),
        "native_session_id": native_session_id,
        "usage": usage,
        "error": error_summary
    })
}

fn extract_cli_version_field(payload: &Value) -> Result<String, String> {
    let config = payload.get("config").unwrap_or(payload);
    let raw = match config.get("cli_version") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.trim().to_string(),
        _ => return Err("cli_version 必须是字符串。".to_string()),
    };
    validate_cli_version(&raw)?;
    Ok(raw)
}

pub fn dispatch_json(method: &str, payload: &Value) -> Result<Value, String> {
    match method {
        "get_metadata" => Ok(provider_metadata()),
        "resolve_presets" => Ok(resolve_presets(payload)),
        "build_version_command" => {
            let executable = payload.get("executable").and_then(Value::as_str);
            Ok(json!({ "argv": build_version_command(executable) }))
        }
        "build_command" => build_command(payload),
        "create_parse_state" => Ok(create_parse_state()),
        "parse_stdout_line" => {
            let line = payload.get("line").and_then(Value::as_str).unwrap_or("");
            let (events, state) = parse_stdout_line(line, payload.get("state"));
            Ok(json!({ "events": events, "state": state }))
        }
        "finalize" => {
            let return_code = payload
                .get("exit_code")
                .or_else(|| payload.get("return_code"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let stderr_text = payload
                .get("stderr")
                .or_else(|| payload.get("stderr_text"))
                .and_then(Value::as_str)
                .unwrap_or("");
            Ok(finalize_stream(
                return_code,
                stderr_text,
                payload.get("state"),
            ))
        }
        "build_auth_login_command" => {
            let executable = payload.get("executable").and_then(Value::as_str);
            Ok(build_auth_login_command(executable))
        }
        "parse_auth_output" => {
            let output = payload.get("output").and_then(Value::as_str).unwrap_or("");
            Ok(parse_auth_output(output))
        }
        "build_auth_status_command" => {
            let executable = payload.get("executable").and_then(Value::as_str);
            Ok(json!({ "argv": build_auth_status_command(executable) }))
        }
        "parse_auth_status" => {
            let return_code = payload
                .get("return_code")
                .or_else(|| payload.get("exit_code"))
                .and_then(Value::as_i64)
                .unwrap_or(1);
            let stdout = payload.get("stdout").and_then(Value::as_str).unwrap_or("");
            let stderr = payload.get("stderr").and_then(Value::as_str).unwrap_or("");
            Ok(parse_auth_status(return_code, stdout, stderr))
        }
        "build_auth_logout_command" => {
            let executable = payload.get("executable").and_then(Value::as_str);
            Ok(json!({ "argv": build_auth_logout_command(executable) }))
        }
        "build_list_models_command" | "build_models_command" => {
            let executable = payload.get("executable").and_then(Value::as_str);
            Ok(json!({ "argv": build_list_models_command(executable) }))
        }
        "parse_models_output" => {
            let stdout = payload.get("stdout").and_then(Value::as_str).unwrap_or("");
            Ok(json!({ "models": parse_models_output(stdout) }))
        }
        "build_list_models_http_request" => match build_list_models_http_request(payload)? {
            Some(spec) => Ok(spec),
            None => Ok(Value::Null),
        },
        "parse_models_http_response" => {
            let body = payload.get("body").and_then(Value::as_str).unwrap_or("");
            Ok(json!({ "models": parse_models_http_response(body) }))
        }
        "list_models" => {
            if let Some(body) = payload.get("body").and_then(Value::as_str) {
                return Ok(json!({ "models": parse_models_http_response(body) }));
            }
            if let Some(stdout) = payload.get("stdout").and_then(Value::as_str) {
                return Ok(json!({ "models": parse_models_output(stdout) }));
            }
            let http_request = build_list_models_http_request(payload)?;
            let executable = payload.get("executable").and_then(Value::as_str);
            Ok(json!({
                "models": [],
                "command": build_list_models_command(executable),
                "http_request": http_request
            }))
        }
        "get_module_catalog" => {
            let cli_version = extract_cli_version_field(payload)?;
            Ok(module_catalog_entries(&cli_version))
        }
        "get_module_specs" => {
            let empty_agent = json!({});
            let agent = payload.get("agent").unwrap_or(&empty_agent);
            let version_source = payload
                .get("cli_version")
                .or_else(|| payload.pointer("/config/cli_version"))
                .or_else(|| agent.get("cli_version"));
            let cli_version = value_as_trimmed_string(version_source);
            module_specs_for_agent(agent, &cli_version)
        }
        "set_module_version" => {
            let module_id = value_as_trimmed_string(payload.get("module_id"));
            if module_id != MODULE_ID {
                return Err(format!("不支持更新模块：{module_id}"));
            }
            let raw_version = match payload.get("version") {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(text)) => text.trim().to_string(),
                _ => return Err("cli_version 必须是字符串。".to_string()),
            };
            validate_cli_version(&raw_version)?;
            Ok(json!({
                "module_id": MODULE_ID,
                "version": raw_version,
                "config": { "cli_version": raw_version },
                "sync_agents": { "feature": "ai", "status": "ONLINE" }
            }))
        }
        "validate_global_config" => {
            let cli_version = extract_cli_version_field(payload)?;
            Ok(json!({
                "valid": true,
                "cli_version": cli_version,
                "config": { "cli_version": cli_version }
            }))
        }
        "config_after_save" | "after_save" => {
            let cli_version = extract_cli_version_field(payload)?;
            Ok(json!({
                "ok": true,
                "plugin_id": PLUGIN_ID,
                "module_id": MODULE_ID,
                "cli_version": cli_version,
                "config": { "cli_version": cli_version },
                "sync_agents": { "feature": "ai", "status": "ONLINE" }
            }))
        }
        other => Err(format!("不支持的 AI Provider Wasm 方法：{other}")),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tn_alloc(length: i32) -> i32 {
    let size = length.max(0) as usize;
    let mut buffer = vec![0u8; size].into_boxed_slice();
    let pointer = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    pointer as usize as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn tn_dealloc(pointer: i32, length: i32) {
    let size = length.max(0) as usize;
    if pointer == 0 || size == 0 {
        return;
    }
    unsafe {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            pointer as usize as *mut u8,
            size,
        ));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tn_invoke(pointer: i32, length: i32) -> i64 {
    let input_bytes = if pointer == 0 || length <= 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(pointer as usize as *const u8, length as usize) }
    };
    let envelope: Value = match serde_json::from_slice(input_bytes) {
        Ok(value) => value,
        Err(error) => {
            return write_wasm_response(&json!({
                "ok": false,
                "error": format!("解析调用参数失败：{error}")
            }));
        }
    };
    let method = envelope
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let payload = envelope.get("payload").cloned().unwrap_or(Value::Null);
    let response = match dispatch_json(method, &payload) {
        Ok(data) => json!({ "ok": true, "data": data }),
        Err(error) => json!({ "ok": false, "error": error }),
    };
    write_wasm_response(&response)
}

fn write_wasm_response(value: &Value) -> i64 {
    let mut encoded = serde_json::to_vec(value).unwrap_or_default();
    encoded.shrink_to_fit();
    let mut exact = encoded.into_boxed_slice();
    let output_length = exact.len() as u64;
    let output_pointer = exact.as_mut_ptr() as usize as u64;
    std::mem::forget(exact);
    ((output_pointer << 32) | (output_length & 0xFFFF_FFFF)) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const FIRST_SESSION_ID: &str = "9ec58bfd-4d67-4f5e-83a5-9d907e9c6b1f";
    const TOOL_SESSION_ID: &str = "edb1c8c1-50ba-4f3f-87eb-412d0e9d47c3";

    fn fixture_path(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("backend")
            .join("tasknexus_ai_antigravity")
            .join("fixtures")
            .join(name)
    }

    fn parse_lines(lines: &[&str]) -> (Vec<Value>, Value) {
        let mut state = dispatch_json("create_parse_state", &json!({})).unwrap();
        let mut events = Vec::new();
        for line in lines {
            let step = dispatch_json(
                "parse_stdout_line",
                &json!({ "line": line, "state": state }),
            )
            .unwrap();
            events.extend(step["events"].as_array().unwrap().clone());
            state = step["state"].clone();
        }
        (events, state)
    }

    fn parse_fixture(name: &str) -> (Vec<Value>, Value) {
        let content = std::fs::read_to_string(fixture_path(name)).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        parse_lines(&lines)
    }

    fn events_of<'a>(events: &'a [Value], event_type: &str) -> Vec<&'a Value> {
        events
            .iter()
            .filter(|event| event.get("type").and_then(Value::as_str) == Some(event_type))
            .collect()
    }

    fn joined_text(events: &[Value], event_type: &str) -> String {
        events_of(events, event_type)
            .into_iter()
            .filter_map(|event| event.get("text").and_then(Value::as_str))
            .collect()
    }

    #[test]
    fn metadata_matches_python_contract() {
        let metadata = dispatch_json("get_metadata", &json!({})).unwrap();
        assert_eq!(metadata["provider"], json!("antigravity"));
        assert_eq!(metadata["display_name"], json!("Antigravity"));
        assert_eq!(metadata["icon"], json!("icon-[ri--planet-line]"));
        assert_eq!(metadata["default_executable"], json!("agy"));
        assert_eq!(metadata["supports_native_session"], json!(true));
        assert_eq!(metadata["supports_model_override"], json!(true));
        assert_eq!(metadata["supports_dynamic_mcp"], json!(true));
        assert_eq!(metadata["secret_env_keys"], json!(["GEMINI_API_KEY"]));

        let options = metadata["option_fields"].as_array().unwrap();
        assert_eq!(options.len(), 7);
        let model_provider = options
            .iter()
            .find(|item| item["key"] == "model_provider")
            .unwrap();
        assert_eq!(model_provider["scope"], json!("agent"));
        let skip_permissions = options
            .iter()
            .find(|item| item["key"] == "skip_permissions")
            .unwrap();
        assert_eq!(skip_permissions["dangerous"], json!(true));
        assert_eq!(skip_permissions["default"], json!(false));

        assert_eq!(
            dispatch_json(
                "resolve_presets",
                &json!({ "execution_mode": "read_only", "reasoning_effort": "high" })
            )
            .unwrap(),
            json!({ "mode": "plan", "skip_permissions": false, "effort": "high" })
        );
        assert_eq!(
            dispatch_json(
                "resolve_presets",
                &json!({ "execution_mode": "workspace_edit" })
            )
            .unwrap(),
            json!({ "mode": "accept-edits", "skip_permissions": false })
        );
        assert_eq!(
            dispatch_json(
                "resolve_presets",
                &json!({ "execution_mode": "auto", "reasoning_effort": "max" })
            )
            .unwrap(),
            json!({ "skip_permissions": true, "effort": "max" })
        );
    }

    #[test]
    fn build_command_inline_settings_and_no_stacked_mode_auto() {
        let auto_command = dispatch_json(
            "build_command",
            &json!({
                "prompt": "分析日志",
                "model": "gemini-4-neon-high",
                "session_id": "sess_wasm_1",
                "execution_mode": "auto",
                "reasoning_effort": "high"
            }),
        )
        .unwrap();
        let argv = auto_command["argv"].as_array().unwrap();
        assert_eq!(auto_command["program"], json!("agy"));
        assert!(!argv.iter().any(|item| item == "--mode"));
        assert!(argv.iter().any(|item| item == "--dangerously-skip-permissions"));
        assert!(auto_command["args"].as_array().unwrap().iter().any(|item| item == "sess_wasm_1"));
        let stdin_json: Value = serde_json::from_str(auto_command["stdin"].as_str().unwrap()).unwrap();
        assert_eq!(stdin_json, json!({ "event": "user", "message": { "content": "分析日志" } }));
        assert!(auto_command["stdin"].as_str().unwrap().ends_with('\n'));

        let full_command = dispatch_json(
            "build_command",
            &json!({
                "prompt": "ok",
                "executable": "/usr/local/bin/agy",
                "model": "gemini-4-neon-high",
                "native_session_id": FIRST_SESSION_ID,
                "extra_args": ["--add-dir", "/data/workspaces/extra"],
                "options": {
                    "mode": "accept-edits",
                    "effort": "xhigh",
                    "skip_permissions": true,
                    "sandbox": "true",
                    "disable_slash_commands": 1,
                    "model_provider": "gemini"
                }
            }),
        )
        .unwrap();
        assert_eq!(
            full_command["argv"],
            json!([
                "/usr/local/bin/agy",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--model",
                "gemini-4-neon-high",
                "--effort",
                "xhigh",
                "--conversation",
                FIRST_SESSION_ID,
                "--mode",
                "accept-edits",
                "--dangerously-skip-permissions",
                "--sandbox",
                "--disable-slash-commands",
                "--settings",
                "{\"modelProvider\":\"gemini\"}",
                "--add-dir",
                "/data/workspaces/extra"
            ])
        );
    }

    #[test]
    fn dynamic_mcp_and_sandbox_deny_rules_match_python() {
        let command = dispatch_json(
            "build_command",
            &json!({
                "prompt": "inspect",
                "options": {
                    "mode": "plan",
                    "sandbox": true,
                    "allowed_commands": "*",
                    "model_provider": "gemini"
                },
                "mcp_servers": [
                    {
                        "name": "tasknexus",
                        "transport": "http",
                        "url": "https://tn.example.com/mcp",
                        "headers": { "Authorization": "Bearer secret-token" }
                    }
                ]
            }),
        )
        .unwrap();
        let argv = command["argv"].as_array().unwrap();
        let settings_index = argv.iter().position(|item| item == "--settings").unwrap();
        let settings: Value =
            serde_json::from_str(argv[settings_index + 1].as_str().unwrap()).unwrap();
        assert_eq!(settings["modelProvider"], json!("gemini"));
        let allow = settings["permissions"]["allow"].as_array().unwrap();
        assert!(allow.iter().any(|item| item == "mcp(__tasknexus_dynamic_mcp___tasknexus/*)"));
        assert!(allow.iter().any(|item| item == "mcp(tasknexus/*)"));
        assert!(allow.iter().any(|item| item == "command(*)"));
        let deny = settings["permissions"]["deny"].as_array().unwrap();
        assert_eq!(deny.len(), 21);
        assert!(deny.iter().any(|item| item == "write_file(*)"));
        for denied_command in SANDBOX_WILDCARD_DENY_COMMANDS {
            let rule = format!("command({denied_command})");
            assert!(deny.iter().any(|item| item == &rule));
        }

        let temp_files = command["temp_files"].as_array().unwrap();
        assert_eq!(temp_files.len(), 2);
        assert_eq!(
            temp_files[0]["rel_path"],
            json!(".agents/plugins/__tasknexus_dynamic_mcp__/plugin.json")
        );
        assert_eq!(temp_files[0]["path"], temp_files[0]["rel_path"]);
        assert_eq!(temp_files[0]["scope"], json!("workspace"));
        assert_eq!(temp_files[0]["mode"], json!("0600"));
        assert_eq!(
            temp_files[1]["rel_path"],
            json!(".agents/plugins/__tasknexus_dynamic_mcp__/mcp_config.json")
        );
        let mcp_content: Value =
            serde_json::from_str(temp_files[1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(
            mcp_content["mcpServers"]["tasknexus"]["serverUrl"],
            json!("https://tn.example.com/mcp")
        );
        assert_eq!(
            mcp_content["mcpServers"]["tasknexus"]["disabled"],
            json!(false)
        );
    }

    #[test]
    fn rejects_invalid_build_command_inputs() {
        let invalid_cases = [
            json!({ "options": "auto" }),
            json!({ "options": { "mode": "yolo" } }),
            json!({ "options": { "effort": "ultra" } }),
            json!({ "options": { "model_provider": "openai" } }),
            json!({ "options": { "skip_permissions": "maybe" } }),
            json!({ "options": { "sandbox": 2 } }),
            json!({ "options": { "disable_slash_commands": [] } }),
            json!({ "options": { "sandbox": false, "allowed_commands": "*" } }),
            json!({ "options": { "allowed_commands": "python3;rm" } }),
            json!({ "options": { "allowed_commands": "python3\nid" } }),
            json!({ "extra_args": "--sandbox" }),
            json!({ "model": "--dangerously-skip-permissions" }),
            json!({ "native_session_id": "-1" }),
            json!({ "native_session_id": "abc def" }),
        ];
        for case in invalid_cases {
            assert!(dispatch_json("build_command", &case).is_err(), "{case}");
        }
    }

    #[test]
    fn parses_real_fixtures_and_finalize() {
        let (first_events, first_state) = parse_fixture("doc_first_turn.jsonl");
        assert_eq!(
            events_of(&first_events, "session"),
            vec![&json!({ "type": "session", "native_session_id": FIRST_SESSION_ID })]
        );
        assert_eq!(first_state["session_id"], json!(FIRST_SESSION_ID));
        assert_eq!(joined_text(&first_events, "delta"), "apple\n");
        assert_eq!(
            events_of(&first_events, "usage"),
            vec![&json!({
                "type": "usage",
                "input_tokens": 30384,
                "output_tokens": 4,
                "cache_read_tokens": 0,
                "duration_ms": 1428
            })]
        );

        let (resume_events, _) = parse_fixture("doc_resume.jsonl");
        assert_eq!(
            events_of(&resume_events, "usage"),
            vec![&json!({
                "type": "usage",
                "input_tokens": 30492,
                "output_tokens": 4,
                "cache_read_tokens": 30214,
                "duration_ms": 950
            })]
        );

        let (tool_events, _) = parse_fixture("doc_tool_call.jsonl");
        assert_eq!(
            events_of(&tool_events, "session"),
            vec![&json!({ "type": "session", "native_session_id": TOOL_SESSION_ID })]
        );
        assert_eq!(
            joined_text(&tool_events, "delta"),
            "正在执行命令。\n\n输出为 hello_headless_demo。"
        );
        assert_eq!(
            events_of(&tool_events, "tool_call"),
            vec![&json!({
                "type": "tool_call",
                "id": "step-4",
                "name": "run_command",
                "input": { "CommandLine": "echo hello_headless_demo" }
            })]
        );
        assert_eq!(
            events_of(&tool_events, "tool_result"),
            vec![&json!({
                "type": "tool_result",
                "id": "step-4",
                "output": "hello_headless_demo\r\n",
                "is_error": false
            })]
        );

        let (error_events, error_state) = parse_fixture("invalid_model_error.jsonl");
        assert_eq!(events_of(&error_events, "error").len(), 1);
        let finalized = dispatch_json(
            "finalize",
            &json!({ "state": error_state, "exit_code": 1, "stderr": "ignored" }),
        )
        .unwrap();
        assert_eq!(finalized["events"], json!([]));
        assert!(!finalized["error"].as_str().unwrap().is_empty());

        let stderr_content = std::fs::read_to_string(fixture_path("missing_api_key.stderr.txt")).unwrap();
        let fresh_state = dispatch_json("create_parse_state", &json!({})).unwrap();
        let failed = dispatch_json(
            "finalize",
            &json!({ "state": fresh_state, "exit_code": 1, "stderr": stderr_content }),
        )
        .unwrap();
        assert_eq!(failed["events"].as_array().unwrap().len(), 1);
        assert!(failed["error"].as_str().unwrap().contains("GEMINI_API_KEY"));
    }

    #[test]
    fn parses_denied_actions_thinking_and_subagent() {
        let denied_line = serde_json::to_string(&json!({
            "event": "result",
            "result": {
                "conversation_id": FIRST_SESSION_ID,
                "status": "SUCCESS",
                "response": "",
                "denied_actions": [{ "action": "mcp", "display_name": "McpTool" }]
            }
        }))
        .unwrap();
        let (events, _) = parse_lines(&[&denied_line]);
        assert_eq!(events_of(&events, "error").len(), 1);
        assert!(
            events_of(&events, "error")[0]["message"]
                .as_str()
                .unwrap()
                .contains("McpTool")
        );

        let thought_line = serde_json::to_string(&json!({
            "event": "step_update",
            "step_update": {
                "step_index": 1,
                "state": "ACTIVE",
                "step_type": "agent_response",
                "thinking_delta": "先分析一下"
            }
        }))
        .unwrap();
        let subagent_line = serde_json::to_string(&json!({
            "event": "step_update",
            "step_update": {
                "step_index": 2,
                "state": "DONE",
                "step_type": "subagent",
                "subagent_info": { "subagents": [{ "type_name": "research" }] }
            }
        }))
        .unwrap();
        let (mixed_events, _) = parse_lines(&[&thought_line, &subagent_line]);
        assert_eq!(joined_text(&mixed_events, "thought"), "先分析一下");
        assert_eq!(events_of(&mixed_events, "tool_call").len(), 1);
        assert_eq!(events_of(&mixed_events, "tool_result").len(), 1);
    }

    #[test]
    fn oauth_models_and_module_provider_rpcs() {
        assert_eq!(
            dispatch_json("build_auth_login_command", &json!({ "executable": "agy" })).unwrap(),
            json!({ "argv": ["agy", "login", "--no-browser"], "use_pty": true, "flow": "browser_code" })
        );
        assert_eq!(
            dispatch_json("build_auth_status_command", &json!({ "executable": "agy" })).unwrap(),
            json!({ "argv": ["agy", "login", "--status"] })
        );
        assert_eq!(
            dispatch_json("build_auth_logout_command", &json!({ "executable": "agy" })).unwrap(),
            json!({ "argv": ["agy", "logout"] })
        );

        let parsed_auth = dispatch_json(
            "parse_auth_output",
            &json!({ "output": "Open:\nhttps://accounts.google.com/o/oauth2/auth?client_id=abc\nEnter authorization code:" }),
        )
        .unwrap();
        assert_eq!(
            parsed_auth["auth_url"],
            json!("https://accounts.google.com/o/oauth2/auth?client_id=abc")
        );
        assert_eq!(parsed_auth["needs_input"], json!(true));

        let legacy_auth = dispatch_json(
            "parse_auth_output",
            &json!({ "output": "Error: unexpected argument \"login\"." }),
        )
        .unwrap();
        assert!(legacy_auth["hint"].as_str().unwrap().contains("版本过旧"));

        let status_ok = dispatch_json(
            "parse_auth_status",
            &json!({ "return_code": 0, "stdout": "Signed in as user@gmail.com", "stderr": "" }),
        )
        .unwrap();
        assert_eq!(status_ok["logged_in"], json!(true));
        assert_eq!(status_ok["account"], json!("user@gmail.com"));

        let status_legacy = dispatch_json(
            "parse_auth_status",
            &json!({ "return_code": 2, "stdout": "", "stderr": "Error: unexpected argument \"login\"." }),
        )
        .unwrap();
        assert_eq!(status_legacy["logged_in"], json!(false));
        assert!(status_legacy["error"].as_str().unwrap().contains("版本过旧"));

        let models_stdout = std::fs::read_to_string(fixture_path("models_output.txt")).unwrap();
        let parsed_models =
            dispatch_json("parse_models_output", &json!({ "stdout": models_stdout })).unwrap();
        assert_eq!(
            parsed_models["models"],
            json!([
                "gemini-4-neon-high",
                "gemini-4-neon-xhigh",
                "gemini-4-carbon-high",
                "gemini-4-hydrogen-high",
                "claude-opus-5-5-high",
                "claude-sonnet-5-5-high"
            ])
        );

        let gemini_http = dispatch_json(
            "build_list_models_http_request",
            &json!({
                "options": { "model_provider": "gemini" },
                "env": {
                    "GEMINI_API_KEY": "test-key",
                    "GOOGLE_GEMINI_BASE_URL": "https://proxy.example.com/"
                }
            }),
        )
        .unwrap();
        assert_eq!(
            gemini_http["url"],
            json!("https://proxy.example.com/v1beta/models?key=test-key")
        );

        let parsed_http = dispatch_json(
            "parse_models_http_response",
            &json!({
                "body": serde_json::to_string(&json!({
                    "models": [
                        { "name": "models/gemini-2.5-pro", "supportedGenerationMethods": ["generateContent"] },
                        { "name": "models/text-embedding-004", "supportedGenerationMethods": ["embedContent"] }
                    ]
                })).unwrap()
            }),
        )
        .unwrap();
        assert_eq!(parsed_http["models"], json!(["gemini-2.5-pro"]));

        let catalog = dispatch_json("get_module_catalog", &json!({})).unwrap();
        assert!(catalog.is_array());
        assert_eq!(catalog[0]["id"], json!("ai.antigravity"));
        assert_eq!(catalog[0]["source_type"], json!("offline"));

        let specs = dispatch_json(
            "get_module_specs",
            &json!({ "agent": { "features": ["ai"] }, "cli_version": "1.2.3" }),
        )
        .unwrap();
        assert_eq!(specs[0]["version"], json!("1.2.3"));
        assert_eq!(
            dispatch_json(
                "get_module_specs",
                &json!({ "agent": { "features": [] }, "cli_version": "1.2.3" })
            )
            .unwrap(),
            json!([])
        );

        let updated = dispatch_json(
            "set_module_version",
            &json!({ "module_id": "ai.antigravity", "version": "1.2.3" }),
        )
        .unwrap();
        assert_eq!(updated["version"], json!("1.2.3"));
        assert!(
            dispatch_json(
                "set_module_version",
                &json!({ "module_id": "ai.other", "version": "1.2.3" })
            )
            .is_err()
        );
        assert!(
            dispatch_json(
                "set_module_version",
                &json!({ "module_id": "ai.antigravity", "version": "bad version!" })
            )
            .is_err()
        );

        let after_save = dispatch_json(
            "config_after_save",
            &json!({ "config": { "cli_version": "1.2.3" } }),
        )
        .unwrap();
        assert_eq!(after_save["ok"], json!(true));
        assert_eq!(after_save["cli_version"], json!("1.2.3"));
    }

    #[test]
    fn active_then_done_tool_deduplicated_and_error_captured() {
        let active_line = serde_json::to_string(&json!({
            "event": "step_update",
            "step_update": {
                "conversation_id": "conv-1",
                "step_index": 1,
                "state": "ACTIVE",
                "step_type": "tool",
                "tool_name": "run_command",
                "tool_info": { "name": "run_command", "parameters": { "CommandLine": "false" } }
            }
        }))
        .unwrap();
        let done_line = serde_json::to_string(&json!({
            "event": "step_update",
            "step_update": {
                "conversation_id": "conv-1",
                "step_index": 1,
                "state": "DONE",
                "step_type": "tool",
                "tool_name": "run_command",
                "tool_info": {
                    "name": "run_command",
                    "parameters": { "CommandLine": "false" },
                    "output": "",
                    "error": { "type": "permission_denied", "message": "需要确认" }
                }
            }
        }))
        .unwrap();
        let (events, _) = parse_lines(&[&active_line, &done_line]);
        assert_eq!(events_of(&events, "tool_call").len(), 1);
        assert_eq!(
            events_of(&events, "tool_result"),
            vec![&json!({
                "type": "tool_result",
                "id": "step-1",
                "output": "permission_denied: 需要确认",
                "is_error": true
            })]
        );
    }

    #[test]
    fn allowed_commands_in_plan_mode_and_default_options_and_edge_cases() {
        let command = dispatch_json(
            "build_command",
            &json!({
                "prompt": "--dangerously-skip-permissions 不是参数",
                "options": {
                    "mode": "plan",
                    "sandbox": true,
                    "allowed_commands": "python3, git log, python3, rg"
                }
            }),
        )
        .unwrap();
        let argv = command["argv"].as_array().unwrap();
        assert!(!argv.iter().any(|item| item == "--dangerously-skip-permissions"));
        let settings_index = argv.iter().position(|item| item == "--settings").unwrap();
        let settings: Value =
            serde_json::from_str(argv[settings_index + 1].as_str().unwrap()).unwrap();
        assert_eq!(
            settings,
            json!({
                "permissions": {
                    "allow": ["command(python3)", "command(git log)", "command(rg)"],
                    "deny": ["write_file(*)"]
                }
            })
        );

        let default_command = dispatch_json(
            "build_command",
            &json!({
                "prompt": "ok",
                "options": {
                    "mode": "default",
                    "effort": "default",
                    "model_provider": "default",
                    "skip_permissions": "false",
                    "sandbox": 0,
                    "disable_slash_commands": null
                }
            }),
        )
        .unwrap();
        assert_eq!(
            default_command["argv"],
            json!(["agy", "--input-format", "stream-json", "--output-format", "stream-json"])
        );

        let (bad_events, _) = parse_lines(&[
            "",
            "   ",
            "not json",
            "[]",
            "123",
            "{\"event\":\"unknown\"}",
            "{\"event\":\"step_update\",\"step_update\":42}",
        ]);
        assert!(bad_events.is_empty());

        let ansi_models = dispatch_json(
            "parse_models_output",
            &json!({ "stdout": "\u{001b}[32mgemini-4-neon-high\u{001b}[0m\tGemini\ngemini-4-neon-high   Dup\n" }),
        )
        .unwrap();
        assert_eq!(ansi_models["models"], json!(["gemini-4-neon-high"]));

        assert!(
            dispatch_json(
                "build_list_models_http_request",
                &json!({ "options": { "model_provider": "gemini" }, "env": {} })
            )
            .is_err()
        );
        assert_eq!(
            dispatch_json(
                "build_list_models_http_request",
                &json!({ "options": {}, "env": { "GEMINI_API_KEY": "secret" } })
            )
            .unwrap(),
            Value::Null
        );

        let long_utf8 = "中".repeat(2500);
        let finalized = dispatch_json(
            "finalize",
            &json!({ "exit_code": 2, "stderr": long_utf8 }),
        )
        .unwrap();
        assert_eq!(finalized["error"].as_str().unwrap().chars().count(), 2000);
    }
}
