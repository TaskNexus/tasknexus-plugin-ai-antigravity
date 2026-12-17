from __future__ import annotations

import copy
import json
import re
import urllib.error
import urllib.parse
import urllib.request
from typing import Any

PROVIDER_KEY = "antigravity"
SERVICE_NAME = f"ai.provider.{PROVIDER_KEY}"
DISPLAY_NAME = "Antigravity CLI"
DEFAULT_EXECUTABLE = "agy"
DYNAMIC_MCP_PLUGIN_NAME = "__tasknexus_dynamic_mcp__"
DYNAMIC_MCP_PLUGIN_DIR = f".agents/plugins/{DYNAMIC_MCP_PLUGIN_NAME}"
SANDBOX_WILDCARD_DENY_COMMANDS = (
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
)
STDERR_TAIL_CHARS = 2000

OPTION_DEFAULT = "default"
MODE_CHOICES = (OPTION_DEFAULT, "plan", "accept-edits", "auto")
EFFORT_CHOICES = (OPTION_DEFAULT, "low", "medium", "high", "xhigh", "max")
MODEL_PROVIDER_CHOICES = (OPTION_DEFAULT, "gemini")
SKIP_PERMISSIONS_FLAG = "--dangerously-skip-permissions"

_TRUE_STRINGS = ("1", "true", "yes", "on")
_FALSE_STRINGS = ("", "0", "false", "no", "off")
_IDENTIFIER_PATTERN = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$")
_COMMAND_PREFIX_PATTERN = re.compile(r"^[A-Za-z0-9._/@:+-]+(?: [A-Za-z0-9._/@:+-]+)*$")
_ANSI_PATTERN = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[@-Z\\-_]")
_HTTPS_URL_PATTERN = re.compile(r"https://[^\s<>\"'`\x00-\x1f]+")
_EMAIL_PATTERN = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}")

_METADATA: dict[str, Any] = {
    "provider": PROVIDER_KEY,
    "display_name": DISPLAY_NAME,
    "icon": "icon-[ri--planet-line]",
    "default_executable": DEFAULT_EXECUTABLE,
    "default_runner": "vpn",
    "supports_native_session": True,
    "supports_model_override": True,
    "supports_dynamic_mcp": True,
    "supported_presets": {
        "execution_mode": ["read_only", "workspace_edit", "auto"],
        "reasoning_effort": ["low", "medium", "high", "max"],
    },
    "suggested_models": [
        "gemini-4-neon-high",
        "gemini-4-carbon-high",
        "gemini-4-hydrogen-high",
        "claude-opus-5-5-high",
        "claude-sonnet-5-5-high",
    ],
    "credential_fields": [
        {
            "key": "GEMINI_API_KEY",
            "label": "Gemini API Key",
            "type": "secret",
            "placeholder": "AIza...",
            "description": "直连 Gemini Developer API 时填写（需在全局选项中将「模型提供方」设为 gemini）；留空则使用 Runner HOME 中的登录态或 ADC。",
        },
        {
            "key": "GOOGLE_GEMINI_BASE_URL",
            "label": "API Base URL",
            "type": "url",
            "placeholder": "https://generativelanguage.googleapis.com",
            "description": "使用 Gemini API Key 模式时的自定义中转或代理网关地址；留空使用官方默认地址。",
        },
        {
            "key": "AGY_ADC_AUTH",
            "label": "启用 GCP ADC 认证",
            "type": "select",
            "choices": [
                {"value": "", "label": "关闭（默认）"},
                {"value": "true", "label": "启用（AGY_ADC_AUTH=true）"},
            ],
            "default": "",
            "description": "无头企业环境使用 Google Cloud Application Default Credentials 时启用。",
        },
        {
            "key": "GOOGLE_CLOUD_QUOTA_PROJECT",
            "label": "GCP 配额项目 ID",
            "type": "text",
            "placeholder": "my-gcp-project-id",
            "description": "启用 ADC 认证时可选指定配额项目 ID。",
        },
        {
            "key": "GOOGLE_CLOUD_LOCATION",
            "label": "GCP 区域",
            "type": "text",
            "placeholder": "global",
            "description": "启用 ADC 认证时可选指定区域（如 global、us-central1）。",
        },
    ],
    "secret_env_keys": ["GEMINI_API_KEY"],
    "auth": {
        "modes": ["browser_oauth", "adc", "api_key"],
        "default_mode": "browser_oauth",
        "browser_login": {
            "supported": True,
            "flow": "browser_code",
            "label": "Google 账号浏览器登录",
            "description": "在 Runner 容器中运行 agy login --no-browser，打开授权链接登录后将浏览器返回的授权码粘贴回填。",
            "input_placeholder": "粘贴浏览器返回的授权码（Authorization Code）",
            "supports_status": True,
            "supports_logout": True,
            "options": [],
        },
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
                {"value": "auto", "label": "auto（自动批准编辑与安全命令，需沙箱支持）"},
            ],
            "default": OPTION_DEFAULT,
            "dangerous_values": [],
            "description": "对应 --mode，选「默认」时不传该参数。非交互模式下需要审批的操作会被拒绝。",
        },
        {
            "key": "skip_permissions",
            "label": "跳过所有权限确认",
            "type": "bool",
            "scope": "runtime",
            "default": False,
            "dangerous": True,
            "description": "对应 --dangerously-skip-permissions：自动批准包括命令执行与写文件在内的所有工具调用，只应在隔离的 Runner 中使用。",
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
                {"value": "max", "label": "max"},
            ],
            "default": OPTION_DEFAULT,
            "dangerous_values": [],
            "description": "对应 --effort，控制当前会话的推理强度（取决于所选模型是否支持）。",
        },
        {
            "key": "model_provider",
            "label": "模型提供方",
            "type": "select",
            "scope": "agent",
            "choices": [
                {"value": OPTION_DEFAULT, "label": "默认（Antigravity 账号 / ADC）"},
                {"value": "gemini", "label": "Gemini API Key 直连（--settings modelProvider=gemini）"},
            ],
            "default": OPTION_DEFAULT,
            "dangerous_values": [],
            "description": "选「Gemini API Key 直连」时按次传入 --settings '{\"modelProvider\":\"gemini\"}'，需同时配置 GEMINI_API_KEY。",
        },
        {
            "key": "sandbox",
            "label": "启用终端沙箱",
            "type": "bool",
            "scope": "runtime",
            "default": False,
            "dangerous": False,
            "description": "对应 --sandbox，限制 Agent 启动的本地命令在操作系统沙箱内运行。",
        },
        {
            "key": "allowed_commands",
            "label": "允许命令白名单",
            "type": "string",
            "scope": "runtime",
            "default": "",
            "dangerous": False,
            "description": "逗号分隔的允许命令前缀（如 python3,rg,grep,git log），或配合「启用终端沙箱」填写 * 放行沙箱内只读分析命令（自动拒绝写文件与破坏性命令）。",
        },
        {
            "key": "disable_slash_commands",
            "label": "禁用斜杠命令展开",
            "type": "bool",
            "scope": "runtime",
            "default": False,
            "dangerous": False,
            "description": "对应 --disable-slash-commands，避免以 / 开头的提示词被解析为 CLI 斜杠命令或 Skill。",
        },
    ],
}


def _tail(text: str, limit: int = STDERR_TAIL_CHARS) -> str:
    stripped = str(text or "").strip()
    if len(stripped) <= limit:
        return stripped
    return stripped[-limit:]


def _string_list(value: Any, field_name: str) -> list[str]:
    if value in (None, ""):
        return []
    if not isinstance(value, (list, tuple)):
        raise ValueError(f"{field_name} 必须是字符串列表。")
    return [str(item) for item in value]


def _select_option(options: dict[str, Any], key: str, choices: tuple[str, ...], label: str) -> str:
    value = str(options.get(key) or OPTION_DEFAULT).strip()
    if value not in choices:
        raise ValueError(f"不支持的 Antigravity {label}：{value}")
    return value


def _bool_option(value: Any, field_name: str) -> bool:
    if value is None:
        return False
    if isinstance(value, bool):
        return value
    if isinstance(value, int) and value in (0, 1):
        return bool(value)
    if isinstance(value, str):
        normalized = value.strip().lower()
        if normalized in _TRUE_STRINGS:
            return True
        if normalized in _FALSE_STRINGS:
            return False
    raise ValueError(f"选项 {field_name} 必须是布尔值。")


def _validate_identifier(value: str, label: str) -> str:
    if value and not _IDENTIFIER_PATTERN.match(value):
        raise ValueError(f"不合法的 Antigravity {label}：{value}")
    return value


def _parse_allowed_commands(value: Any, *, sandbox: bool) -> list[str]:
    if value in (None, ""):
        return []
    if isinstance(value, str):
        raw_items = value.split(",")
    elif isinstance(value, (list, tuple)):
        raw_items = [str(item) for item in value]
    else:
        raise ValueError("allowed_commands 必须是逗号分隔字符串或字符串列表。")
    commands: list[str] = []
    for raw_item in raw_items:
        text = str(raw_item or "")
        if "\n" in text or "\r" in text:
            raise ValueError(f"不合法的允许命令前缀（禁止换行符）：{text!r}")
        cleaned = " ".join(text.strip().split())
        if not cleaned:
            continue
        if cleaned == "*":
            if not sandbox:
                raise ValueError("仅在启用终端沙箱（sandbox=true）时允许将 allowed_commands 设为 *。")
            if "*" not in commands:
                commands.append("*")
            continue
        if not _COMMAND_PREFIX_PATTERN.match(cleaned):
            raise ValueError(f"不合法的允许命令前缀（禁止通配符或特殊字符）：{cleaned}")
        if cleaned not in commands:
            commands.append(cleaned)
    return commands


def _int_or_none(value: Any) -> int | None:
    if isinstance(value, bool):
        return None
    if isinstance(value, int):
        return value
    if isinstance(value, float):
        return int(value)
    return None


def _stringify(value: Any) -> str:
    if value is None:
        return ""
    if isinstance(value, str):
        return value
    return json.dumps(value, ensure_ascii=False)


class AntigravityProvider:
    def get_metadata(self) -> dict[str, Any]:
        return copy.deepcopy(_METADATA)

    def resolve_presets(self, presets: dict[str, Any]) -> dict[str, Any]:
        resolved: dict[str, Any] = {}
        execution_mode = str(presets.get("execution_mode") or "").strip()
        if execution_mode == "read_only":
            resolved["mode"] = "plan"
            resolved["skip_permissions"] = False
        elif execution_mode == "workspace_edit":
            resolved["mode"] = "accept-edits"
            resolved["skip_permissions"] = False
        elif execution_mode == "auto":
            resolved["skip_permissions"] = True
        reasoning_effort = str(presets.get("reasoning_effort") or "").strip()
        if reasoning_effort in ("low", "medium", "high", "max"):
            resolved["effort"] = reasoning_effort
        return resolved

    def create_parse_state(self) -> dict[str, Any]:
        return {
            "session_id": "",
            "error_emitted": False,
            "emitted_errors": [],
            "started_tool_ids": [],
            "finished_tool_ids": [],
            "text_emitted": False,
            "last_text_step": None,
            "tool_since_text": False,
            "thought_emitted": False,
            "last_thought_step": None,
            "tool_since_thought": False,
        }

    def build_version_command(self, executable: str) -> list[str]:
        return [str(executable or DEFAULT_EXECUTABLE), "--version"]

    def build_auth_login_command(self, executable: str, login_options: dict[str, Any] | None = None) -> dict[str, Any]:
        return {
            "argv": [str(executable or DEFAULT_EXECUTABLE), "login", "--no-browser"],
            "use_pty": True,
            "flow": "browser_code",
        }

    def parse_auth_output(self, output: str) -> dict[str, Any]:
        cleaned = _ANSI_PATTERN.sub("", str(output or ""))
        if 'unexpected argument "login"' in cleaned:
            return {
                "auth_url": "",
                "user_code": "",
                "needs_input": False,
                "input_prompt": "",
                "hint": "当前 Runner 中的 Antigravity CLI 版本过旧，不支持 agy login 子命令，请重建并升级 Runner 镜像中的 agy 版本。",
            }
        auth_url = ""
        for match in _HTTPS_URL_PATTERN.finditer(cleaned):
            url = match.group(0).rstrip(".,;:!?)]}'\"")
            if "accounts.google.com" in url or "antigravity.google" in url or not auth_url:
                auth_url = url
                if "accounts.google.com" in url:
                    break
        lowered = cleaned.lower()
        needs_input = any(
            token in lowered
            for token in ("authorization code", "enter code", "paste", "verification code", "enter the code")
        ) or bool(auth_url)
        return {
            "auth_url": auth_url,
            "user_code": "",
            "needs_input": needs_input,
            "input_prompt": "完成 Google 浏览器授权后，将页面显示的授权码粘贴到下方并提交。",
            "hint": "",
        }

    def build_auth_status_command(self, executable: str) -> list[str]:
        return [str(executable or DEFAULT_EXECUTABLE), "login", "--status"]

    def parse_auth_status(self, return_code: int, stdout: str, stderr: str) -> dict[str, Any]:
        combined = _ANSI_PATTERN.sub("", f"{stdout or ''}\n{stderr or ''}").strip()
        if 'unexpected argument "login"' in combined:
            return {
                "logged_in": False,
                "auth_method": "unknown",
                "account": "",
                "detail": "",
                "error": "当前 Runner 中的 Antigravity CLI 版本过旧，不支持 agy login --status，请升级 Runner 镜像中的 agy 版本。",
            }
        email_match = _EMAIL_PATTERN.search(combined)
        account = email_match.group(0) if email_match else ""
        if return_code == 0:
            auth_method = "adc" if "adc" in combined.lower() else "browser_oauth"
            return {
                "logged_in": True,
                "auth_method": auth_method,
                "account": account,
                "detail": combined[:300],
                "error": "",
            }
        return {
            "logged_in": False,
            "auth_method": "none",
            "account": "",
            "detail": combined[:300],
            "error": "",
        }

    def build_auth_logout_command(self, executable: str) -> list[str]:
        return [str(executable or DEFAULT_EXECUTABLE), "logout"]

    def build_list_models_command(self, executable: str) -> list[str]:
        return [str(executable or DEFAULT_EXECUTABLE), "models"]

    def parse_models_output(self, stdout: str, stderr: str = "") -> list[str]:
        cleaned = _ANSI_PATTERN.sub("", stdout or "")
        models: list[str] = []
        for raw_line in cleaned.splitlines():
            line = raw_line.strip()
            if not line or line.endswith((":", "...")) or line.lower().startswith("fetching "):
                continue
            token = line.split("\t", 1)[0].split(None, 1)[0].strip()
            if _IDENTIFIER_PATTERN.match(token) and token.lower() not in {"available", "models", "model", "name"}:
                models.append(token)
        return list(dict.fromkeys(models))

    def list_models(self, request: dict[str, Any]) -> list[str]:
        options = request.get("options") if isinstance(request.get("options"), dict) else {}
        model_provider = _select_option(options, "model_provider", MODEL_PROVIDER_CHOICES, "模型提供方")
        if model_provider != "gemini":
            return []
        env = request.get("env") if isinstance(request.get("env"), dict) else {}
        api_key = str(env.get("GEMINI_API_KEY") or "").strip()
        if not api_key:
            raise ValueError("未配置 GEMINI_API_KEY，无法从 Gemini 接口拉取模型列表。")
        base_url = str(
            env.get("GOOGLE_GEMINI_BASE_URL") or "https://generativelanguage.googleapis.com"
        ).strip().rstrip("/")
        query = urllib.parse.urlencode({"key": api_key})
        url = (
            f"{base_url}/models?{query}"
            if base_url.endswith(("/v1", "/v1beta"))
            else f"{base_url}/v1beta/models?{query}"
        )
        timeout = float(request.get("timeout_seconds") or 15)
        proxy_url = str(request.get("proxy_url") or "").strip()
        http_request = urllib.request.Request(url, headers={"Accept": "application/json"}, method="GET")
        open_request = (
            urllib.request.build_opener(urllib.request.ProxyHandler({"http": proxy_url, "https": proxy_url})).open
            if proxy_url
            else urllib.request.urlopen
        )
        try:
            with open_request(http_request, timeout=timeout) as response:
                payload = json.loads(response.read().decode("utf-8"))
        except urllib.error.HTTPError as error:
            raise RuntimeError(f"拉取 Gemini 模型列表失败（HTTP {error.code}）。") from error
        except (urllib.error.URLError, TimeoutError, OSError, ValueError) as error:
            raise RuntimeError(f"拉取 Gemini 模型列表失败：{error}") from error
        items = payload.get("models") if isinstance(payload, dict) else payload
        if not isinstance(items, list):
            return []
        models: list[str] = []
        for item in items:
            if not isinstance(item, dict):
                continue
            methods = item.get("supportedGenerationMethods")
            if isinstance(methods, list) and "generateContent" not in methods:
                continue
            name = str(item.get("name") or item.get("id") or "").strip()
            if name.startswith("models/"):
                name = name[len("models/"):]
            if name:
                models.append(name)
        return list(dict.fromkeys(models))

    def build_command(self, request: dict[str, Any]) -> dict[str, Any]:
        prompt = str(request.get("prompt") or "")
        executable = str(request.get("executable") or "").strip() or DEFAULT_EXECUTABLE
        model = _validate_identifier(str(request.get("model") or "").strip(), "模型名称")
        session_id = _validate_identifier(str(request.get("native_session_id") or "").strip(), "会话 ID")
        extra_args = _string_list(request.get("extra_args"), "extra_args")
        options = request.get("options") or {}
        if not isinstance(options, dict):
            raise ValueError("options 必须是对象。")

        mode = _select_option(options, "mode", MODE_CHOICES, "执行模式")
        effort = _select_option(options, "effort", EFFORT_CHOICES, "推理强度")
        model_provider = _select_option(options, "model_provider", MODEL_PROVIDER_CHOICES, "模型提供方")
        skip_permissions = _bool_option(options.get("skip_permissions"), "skip_permissions")
        sandbox = _bool_option(options.get("sandbox"), "sandbox")
        disable_slash_commands = _bool_option(options.get("disable_slash_commands"), "disable_slash_commands")
        allowed_commands = _parse_allowed_commands(options.get("allowed_commands"), sandbox=sandbox)

        temp_files: list[dict[str, str]] = []
        session_settings: dict[str, Any] = {}
        allow_rules: list[str] = []
        deny_rules: list[str] = []
        mcp_servers = request.get("mcp_servers") or []
        if mcp_servers:
            mcp_payload: dict[str, Any] = {}
            for server in mcp_servers:
                server_name = str(server["name"])
                entry: dict[str, Any] = {
                    "serverUrl": str(server["url"]),
                    "disabled": False,
                }
                headers = server.get("headers") or {}
                if headers:
                    entry["headers"] = {str(key): str(value) for key, value in headers.items()}
                mcp_payload[server_name] = entry
                allow_rules.append(f"mcp({DYNAMIC_MCP_PLUGIN_NAME}_{server_name}/*)")
                allow_rules.append(f"mcp({server_name}/*)")
            temp_files.append(
                {
                    "rel_path": f"{DYNAMIC_MCP_PLUGIN_DIR}/plugin.json",
                    "content": json.dumps({"name": DYNAMIC_MCP_PLUGIN_NAME}, ensure_ascii=False),
                    "mode": "0600",
                    "scope": "workspace",
                }
            )
            temp_files.append(
                {
                    "rel_path": f"{DYNAMIC_MCP_PLUGIN_DIR}/mcp_config.json",
                    "content": json.dumps({"mcpServers": mcp_payload}, ensure_ascii=False),
                    "mode": "0600",
                    "scope": "workspace",
                }
            )
        for command_prefix in allowed_commands:
            allow_rules.append(f"command({command_prefix})")
        if not skip_permissions and allowed_commands:
            if mode == "plan":
                deny_rules.append("write_file(*)")
            if "*" in allowed_commands:
                for denied_command in SANDBOX_WILDCARD_DENY_COMMANDS:
                    deny_rules.append(f"command({denied_command})")
        if allow_rules or deny_rules:
            permissions_settings: dict[str, Any] = {}
            if allow_rules:
                permissions_settings["allow"] = allow_rules
            if deny_rules:
                permissions_settings["deny"] = deny_rules
            session_settings["permissions"] = permissions_settings
        if model_provider == "gemini":
            session_settings["modelProvider"] = "gemini"

        argv = [executable, "--input-format", "stream-json", "--output-format", "stream-json"]
        if model:
            argv += ["--model", model]
        if effort != OPTION_DEFAULT:
            argv += ["--effort", effort]
        if session_id:
            argv += ["--conversation", session_id]
        if mode != OPTION_DEFAULT:
            argv += ["--mode", mode]
        if skip_permissions:
            argv.append(SKIP_PERMISSIONS_FLAG)
        if sandbox:
            argv.append("--sandbox")
        if disable_slash_commands:
            argv.append("--disable-slash-commands")
        if session_settings:
            argv += ["--settings", json.dumps(session_settings, separators=(",", ":"))]
        argv += extra_args

        stdin_payload = json.dumps({"event": "user", "message": {"content": prompt}}, ensure_ascii=False) + "\n"
        result: dict[str, Any] = {"argv": argv, "stdin": stdin_payload}
        if temp_files:
            result["temp_files"] = temp_files
        return result

    def parse_stdout_line(self, line: str, state: dict[str, Any]) -> list[dict[str, Any]]:
        try:
            text = str(line or "").strip()
            if not text:
                return []
            payload = json.loads(text)
        except (TypeError, ValueError):
            return []
        if not isinstance(payload, dict):
            return []
        try:
            return self._dispatch(payload, state)
        except Exception:
            return []

    def finalize(self, return_code: int, stderr_text: str, state: dict[str, Any]) -> list[dict[str, Any]]:
        if return_code == 0 or state.get("error_emitted"):
            return []
        message = _tail(stderr_text) or f"{DISPLAY_NAME} 进程异常退出（退出码 {return_code}）。"
        state["error_emitted"] = True
        return [{"type": "error", "message": message}]

    def _dispatch(self, payload: dict[str, Any], state: dict[str, Any]) -> list[dict[str, Any]]:
        event_name = payload.get("event")
        if event_name == "init":
            return self._session_event(payload.get("conversation_id"), state)
        if event_name == "step_update":
            return self._handle_step_update(payload.get("step_update"), state)
        if event_name == "result":
            return self._handle_result(payload.get("result"), state)
        return []

    @staticmethod
    def _session_event(conversation_id: Any, state: dict[str, Any]) -> list[dict[str, Any]]:
        value = str(conversation_id or "").strip()
        if not value or state.get("session_id"):
            return []
        state["session_id"] = value
        return [{"type": "session", "native_session_id": value}]

    @staticmethod
    def _error_event(message: str, state: dict[str, Any]) -> list[dict[str, Any]]:
        emitted = state.setdefault("emitted_errors", [])
        if message in emitted:
            return []
        emitted.append(message)
        state["error_emitted"] = True
        return [{"type": "error", "message": message}]

    @staticmethod
    def _emit_chunk(text: str, step_index: Any, state: dict[str, Any], *, thinking: bool) -> dict[str, Any]:
        prefix = "thought" if thinking else "text"
        last_step = state.get(f"last_{prefix}_step")
        separate = bool(state.get(f"{prefix}_emitted")) and (
            bool(state.get(f"tool_since_{prefix}"))
            or (step_index is not None and last_step is not None and step_index != last_step)
        )
        state[f"{prefix}_emitted"] = True
        state[f"tool_since_{prefix}"] = False
        if step_index is not None:
            state[f"last_{prefix}_step"] = step_index
        if separate:
            text = "\n\n" + text
        return {"type": "thought" if thinking else "delta", "text": text}

    def _handle_step_update(self, step: Any, state: dict[str, Any]) -> list[dict[str, Any]]:
        if not isinstance(step, dict):
            return []
        events = self._session_event(step.get("conversation_id"), state)
        step_type = str(step.get("step_type") or "")
        step_index = step.get("step_index")
        if step_type == "agent_response":
            thought_delta = step.get("thinking_delta")
            if not isinstance(thought_delta, str) or not thought_delta:
                thought_delta = step.get("thought_delta")
            if isinstance(thought_delta, str) and thought_delta:
                events.append(self._emit_chunk(thought_delta, step_index, state, thinking=True))
            text_delta = step.get("text_delta")
            if isinstance(text_delta, str) and text_delta:
                events.append(self._emit_chunk(text_delta, step_index, state, thinking=False))
            return events
        if step_type == "tool" or isinstance(step.get("tool_info"), dict):
            return events + self._handle_tool_step(step, state)
        if isinstance(step.get("subagent_info"), dict):
            return events + self._handle_subagent_step(step, state)
        return events

    def _handle_tool_step(self, step: dict[str, Any], state: dict[str, Any]) -> list[dict[str, Any]]:
        tool_info = step.get("tool_info") if isinstance(step.get("tool_info"), dict) else {}
        step_index = step.get("step_index")
        tool_id = str(
            tool_info.get("id")
            or tool_info.get("call_id")
            or (f"step-{step_index}" if step_index is not None else "")
        ).strip()
        if not tool_id:
            return []
        state["tool_since_text"] = True
        state["tool_since_thought"] = True
        tool_name = str(tool_info.get("name") or step.get("tool_name") or "tool").strip() or "tool"
        parameters = tool_info.get("parameters")
        events: list[dict[str, Any]] = []
        started = state.setdefault("started_tool_ids", [])
        if tool_id not in started:
            started.append(tool_id)
            events.append(
                {
                    "type": "tool_call",
                    "id": tool_id,
                    "name": tool_name,
                    "input": parameters if parameters is not None else {},
                }
            )
        step_state = str(step.get("state") or "").upper()
        has_result = step_state == "DONE" or "output" in tool_info or tool_info.get("error") is not None
        finished = state.setdefault("finished_tool_ids", [])
        if has_result and tool_id not in finished:
            finished.append(tool_id)
            output_text = _stringify(tool_info.get("output"))
            error_info = tool_info.get("error")
            is_error = error_info is not None
            if isinstance(error_info, dict):
                error_type = str(error_info.get("type") or "").strip()
                error_message = str(error_info.get("message") or "").strip()
                detail = f"{error_type}: {error_message}" if error_type and error_message else (error_message or error_type)
                if detail and detail not in output_text:
                    output_text = f"{output_text}\n{detail}" if output_text else detail
            elif error_info is not None:
                detail = _stringify(error_info)
                if detail and detail not in output_text:
                    output_text = f"{output_text}\n{detail}" if output_text else detail
            events.append(
                {
                    "type": "tool_result",
                    "id": tool_id,
                    "output": output_text,
                    "is_error": is_error,
                }
            )
        return events

    def _handle_subagent_step(self, step: dict[str, Any], state: dict[str, Any]) -> list[dict[str, Any]]:
        subagent_info = step.get("subagent_info")
        if not isinstance(subagent_info, dict):
            return []
        step_index = step.get("step_index")
        tool_id = f"subagent-{step_index}" if step_index is not None else ""
        if not tool_id:
            return []
        state["tool_since_text"] = True
        state["tool_since_thought"] = True
        events: list[dict[str, Any]] = []
        started = state.setdefault("started_tool_ids", [])
        if tool_id not in started:
            started.append(tool_id)
            events.append(
                {
                    "type": "tool_call",
                    "id": tool_id,
                    "name": str(step.get("tool_name") or "subagent"),
                    "input": subagent_info,
                }
            )
        finished = state.setdefault("finished_tool_ids", [])
        if str(step.get("state") or "").upper() == "DONE" and tool_id not in finished:
            finished.append(tool_id)
            events.append(
                {
                    "type": "tool_result",
                    "id": tool_id,
                    "output": _stringify(subagent_info),
                    "is_error": False,
                }
            )
        return events

    def _handle_result(self, result_payload: Any, state: dict[str, Any]) -> list[dict[str, Any]]:
        if not isinstance(result_payload, dict):
            return []
        events = self._session_event(result_payload.get("conversation_id"), state)
        status_text = str(result_payload.get("status") or "").strip().upper()
        if status_text and status_text != "SUCCESS":
            error_message = str(result_payload.get("error") or "").strip()
            if not error_message:
                error_message = f"{DISPLAY_NAME} 运行未成功结束（status={status_text}）。"
            events.extend(self._error_event(error_message, state))
        else:
            response_text = result_payload.get("response")
            if isinstance(response_text, str) and response_text:
                events.append({"type": "message", "text": response_text})
            elif not state.get("text_emitted"):
                denied_actions = result_payload.get("denied_actions")
                if isinstance(denied_actions, list) and denied_actions:
                    denied_names = [
                        str(item.get("display_name") or item.get("action") or "").strip()
                        for item in denied_actions
                        if isinstance(item, dict)
                    ]
                    denied_text = "、".join(name for name in denied_names if name) or "unknown"
                    events.extend(
                        self._error_event(
                            f"{DISPLAY_NAME} 所需工具权限被非交互模式拒绝（{denied_text}），未产生输出。",
                            state,
                        )
                    )
        usage_event = self._usage_event(result_payload)
        if usage_event is not None:
            events.append(usage_event)
        return events

    @staticmethod
    def _usage_event(result_payload: dict[str, Any]) -> dict[str, Any] | None:
        usage = result_payload.get("usage") if isinstance(result_payload.get("usage"), dict) else {}
        event: dict[str, Any] = {}
        uncached_input = _int_or_none(usage.get("input_tokens"))
        cache_read = _int_or_none(usage.get("cache_read_tokens"))
        output_tokens = _int_or_none(usage.get("output_tokens"))
        if uncached_input is not None or cache_read is not None:
            total_input = (uncached_input or 0) + (cache_read or 0)
            if total_input > 0 or (uncached_input or 0) > 0:
                event["input_tokens"] = total_input
        if output_tokens is not None and (output_tokens > 0 or "input_tokens" in event):
            event["output_tokens"] = output_tokens
        if cache_read is not None and (cache_read > 0 or "input_tokens" in event):
            event["cache_read_tokens"] = cache_read
        duration_seconds = result_payload.get("duration_seconds")
        if isinstance(duration_seconds, (int, float)) and not isinstance(duration_seconds, bool) and duration_seconds > 0:
            event["duration_ms"] = int(round(duration_seconds * 1000))
        if not event:
            return None
        return {"type": "usage", **event}
