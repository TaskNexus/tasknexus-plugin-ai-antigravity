# tasknexus-plugin-ai-antigravity

TaskNexus AI 底座插件（`ai` 2.x）的 Google Antigravity CLI（`agy`）厂商插件。纯后端，没有前端工程，也没有数据库迁移。

- 插件 ID：`ai_antigravity`
- 服务名：`ai.provider.antigravity`（底座通过 `list_services("ai.provider.")` 发现）
- 契约：底座仓库 `docs/RUNTIME_CONTRACT.md` 第 1 节
- 核对版本：`agy 1.5.14`

本插件只负责把一次运行请求翻译成命令行与 stdin、把 CLI 的 stdout 翻译成底座事件；进程的启动、`cwd`、`HOME`、环境变量、超时与取消都由底座 / Runner 处理。

## 命令

```text
agy --input-format stream-json --output-format stream-json \
    [--model <模型>] [--effort <强度>] [--conversation <会话 ID>] \
    [--mode <模式>] [--dangerously-skip-permissions] [--sandbox] \
    [--disable-slash-commands] [--settings '{"modelProvider":"gemini"}'] \
    [全局 extra_args...]
```

- prompt 通过 **stdin** 以单行 NDJSON 传入：`{"event":"user","message":{"content":"<prompt>"}}\n`；写入后关闭 stdin，`agy` 完成当前轮次并输出 `result` 后退出。
- 不使用 `-p` 传 prompt：`agy -p` 仅接受命令行参数且不从 stdin 读取。
- 版本检测：`agy --version`。
- 模型列表：
  - 默认（账号登录 / ADC）：执行 `agy models` 解析可用模型 slug。
  - `model_provider = gemini`：通过 `GEMINI_API_KEY` 与可选 `GOOGLE_GEMINI_BASE_URL` 请求 Gemini `/v1beta/models` 接口。

事件映射：

| CLI 输出 | 底座事件 |
| :-- | :-- |
| `init` 的 `conversation_id` | `session` |
| `step_update`（`step_type=agent_response`、`text_delta`） | `delta`（跨步骤或工具调用后补 `\n\n`） |
| `step_update`（`step_type=agent_response`、`thinking_delta`/`thought_delta`） | `thought` |
| `step_update`（`step_type=tool`） | `tool_call` / `tool_result`（按 `id`/`step-<index>` 去重；含 `error` 时 `is_error=true`） |
| `step_update`（`subagent_info`） | `tool_call` / `tool_result` |
| `result`（`status=SUCCESS`） | `message`（兜底全文）与 `usage`（`input_tokens = uncached + cache_read_tokens`） |
| `result`（`status!=SUCCESS`） | `error` |

## 续聊

`supports_native_session = true`。首轮从 `init`（或 `step_update`/`result`）获取 `conversation_id`，续聊时传入 `--conversation <conversation_id>`。

## 选项

| 选项 | 类型 | 默认 | 说明 |
| :-- | :-- | :-- | :-- |
| `mode` | select | `default` | 对应 `--mode`：`default`（不传）、`plan`、`accept-edits`、`auto` |
| `skip_permissions` | bool | `false` | **危险**。对应 `--dangerously-skip-permissions`，跳过所有工具权限确认 |
| `effort` | select | `default` | 对应 `--effort`：`low` / `medium` / `high` / `xhigh` / `max` |
| `model_provider` | select | `default` | `default`（账号 OAuth / ADC）或 `gemini`（按次传入 `--settings '{"modelProvider":"gemini"}'`） |
| `sandbox` | bool | `false` | 对应 `--sandbox`，启用终端沙箱 |
| `allowed_commands` | string | `""` | 逗号分隔的允许命令前缀（如 `python3,rg,grep,git log`），注入 `--settings permissions.allow`（禁止通配符 `*`，`mode=plan` 时同时添加 `permissions.deny: ["write_file(*)"]`） |
| `disable_slash_commands` | bool | `false` | 对应 `--disable-slash-commands`，禁用 `/` 斜杠命令和 Skill 展开 |

## 凭证与认证

支持三种认证方式：

1. **Runner `HOME` 账号登录**：在 Runner 容器中以目标 `HOME` 运行交互式 `agy` 完成 OAuth（远程无浏览器环境会输出授权链接与回填码）。
2. **Google Cloud ADC**：在 Agent 凭证中将 `AGY_ADC_AUTH` 设为 `true`，可选填写 `GOOGLE_CLOUD_QUOTA_PROJECT` 与 `GOOGLE_CLOUD_LOCATION`，并在目标 `HOME` 准备好 ADC 凭证。
3. **Gemini API Key 直连**：将全局选项 `model_provider` 设为 `gemini`，并配置 `GEMINI_API_KEY`（可选 `GOOGLE_GEMINI_BASE_URL`）。

## MCP 配置位置

`supports_dynamic_mcp = true`。

- 动态挂载（按次运行）：通过底座 `temp_files`（`scope = "workspace"`）在执行工作区写入临时插件 `.agents/plugins/__tasknexus_dynamic_mcp__/{plugin.json, mcp_config.json}`，敏感 `headers` 经 `TASKNEXUS_AI_SECRET_*` 占位符抽离传输，进程退出后自动清理，不污染共享 `HOME` 或仓库原有 `.agents/mcp_config.json`。
- 静态配置：`<home_dir>/.gemini/config/mcp_config.json` 或 `<cwd>/.agents/mcp_config.json`。

## 开发与测试

测试只依赖标准库，可以脱离宿主运行：

```bash
cd backend
python -m unittest tasknexus_ai_antigravity.tests -v
```

打包：

```bash
python ops/plugins/build_plugin.py tasknexus-plugin-ai-antigravity --strict-imports
```
