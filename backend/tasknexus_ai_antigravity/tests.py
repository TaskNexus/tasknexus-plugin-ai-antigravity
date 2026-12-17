import json
import unittest
from pathlib import Path
from unittest import mock

from .provider import SERVICE_NAME, AntigravityProvider

FIXTURES = Path(__file__).resolve().parent / "fixtures"
FIRST_SESSION_ID = "9ec58bfd-4d67-4f5e-83a5-9d907e9c6b1f"
TOOL_SESSION_ID = "edb1c8c1-50ba-4f3f-87eb-412d0e9d47c3"
BASE_ARGV = ["agy", "--input-format", "stream-json", "--output-format", "stream-json"]


def _request(**overrides):
    request = {
        "prompt": "只回复 OK",
        "executable": "agy",
        "model": "",
        "native_session_id": "",
        "extra_args": [],
        "options": {},
    }
    request.update(overrides)
    return request


def _parse_lines(lines, provider=None, state=None):
    provider = provider or AntigravityProvider()
    state = state if state is not None else provider.create_parse_state()
    events = []
    for line in lines:
        events.extend(provider.parse_stdout_line(line, state))
    return events, state


def _parse_fixture(name):
    return _parse_lines((FIXTURES / name).read_text(encoding="utf-8").splitlines())


def _events_of(events, event_type):
    return [event for event in events if event["type"] == event_type]


def _joined_text(events, event_type):
    return "".join(event["text"] for event in _events_of(events, event_type))


class MetadataTests(unittest.TestCase):
    def test_service_name(self):
        self.assertEqual(SERVICE_NAME, "ai.provider.antigravity")

    def test_metadata_fields(self):
        metadata = AntigravityProvider().get_metadata()
        self.assertEqual(metadata["provider"], "antigravity")
        self.assertEqual(metadata["display_name"], "Antigravity CLI")
        self.assertEqual(metadata["icon"], "icon-[ri--planet-line]")
        self.assertEqual(metadata["default_executable"], "agy")
        self.assertTrue(metadata["supports_native_session"])
        self.assertTrue(metadata["supports_model_override"])
        self.assertTrue(metadata["supports_dynamic_mcp"])
        self.assertIn("gemini-4-neon-high", metadata["suggested_models"])
        self.assertEqual(metadata["secret_env_keys"], ["GEMINI_API_KEY"])
        self.assertEqual(
            {field["key"]: field["type"] for field in metadata["credential_fields"]},
            {
                "GEMINI_API_KEY": "secret",
                "GOOGLE_GEMINI_BASE_URL": "url",
                "AGY_ADC_AUTH": "select",
                "GOOGLE_CLOUD_QUOTA_PROJECT": "text",
                "GOOGLE_CLOUD_LOCATION": "text",
            },
        )
        option_map = {field["key"]: field for field in metadata["option_fields"]}
        self.assertEqual(
            set(option_map.keys()),
            {"mode", "skip_permissions", "effort", "model_provider", "sandbox", "allowed_commands", "disable_slash_commands"},
        )
        self.assertIs(option_map["skip_permissions"]["dangerous"], True)
        self.assertIs(option_map["skip_permissions"]["default"], False)
        self.assertEqual(option_map["model_provider"]["scope"], "agent")
        for key in ("mode", "skip_permissions", "effort", "sandbox", "allowed_commands", "disable_slash_commands"):
            self.assertEqual(option_map[key]["scope"], "runtime")
        self.assertEqual(
            metadata["supported_presets"],
            {
                "execution_mode": ["read_only", "workspace_edit", "auto"],
                "reasoning_effort": ["low", "medium", "high", "max"],
            },
        )
        provider = AntigravityProvider()
        self.assertEqual(
            provider.resolve_presets({"execution_mode": "read_only", "reasoning_effort": "high"}),
            {"mode": "plan", "skip_permissions": False, "effort": "high"},
        )
        self.assertEqual(
            provider.resolve_presets({"execution_mode": "workspace_edit"}),
            {"mode": "accept-edits", "skip_permissions": False},
        )
        self.assertEqual(
            provider.resolve_presets({"execution_mode": "auto", "reasoning_effort": "max"}),
            {"skip_permissions": True, "effort": "max"},
        )

    def test_metadata_is_a_copy(self):
        provider = AntigravityProvider()
        provider.get_metadata()["option_fields"].clear()
        self.assertEqual(len(provider.get_metadata()["option_fields"]), 7)

    def test_version_and_list_models_commands(self):
        provider = AntigravityProvider()
        self.assertEqual(provider.build_version_command("/usr/local/bin/agy"), ["/usr/local/bin/agy", "--version"])
        self.assertEqual(provider.build_version_command(""), ["agy", "--version"])
        self.assertEqual(provider.build_list_models_command("/usr/local/bin/agy"), ["/usr/local/bin/agy", "models"])
        self.assertEqual(provider.build_list_models_command(""), ["agy", "models"])


class BuildCommandTests(unittest.TestCase):
    def test_first_turn_uses_stream_json_stdin(self):
        command = AntigravityProvider().build_command(_request())
        self.assertEqual(command["argv"], BASE_ARGV)
        self.assertEqual(
            json.loads(command["stdin"]),
            {"event": "user", "message": {"content": "只回复 OK"}},
        )
        self.assertTrue(command["stdin"].endswith("\n"))

    def test_prompt_never_in_argv(self):
        command = AntigravityProvider().build_command(_request(prompt="--dangerously-skip-permissions 不是参数"))
        self.assertNotIn("--dangerously-skip-permissions", command["argv"])
        self.assertEqual(
            json.loads(command["stdin"])["message"]["content"],
            "--dangerously-skip-permissions 不是参数",
        )

    def test_all_options_and_extra_args_order(self):
        command = AntigravityProvider().build_command(
            _request(
                executable="/usr/local/bin/agy",
                model="gemini-4-neon-high",
                native_session_id=FIRST_SESSION_ID,
                extra_args=["--add-dir", "/data/workspaces/extra"],
                options={
                    "mode": "accept-edits",
                    "effort": "xhigh",
                    "skip_permissions": True,
                    "sandbox": "true",
                    "disable_slash_commands": 1,
                    "model_provider": "gemini",
                },
            )
        )
        self.assertEqual(
            command["argv"],
            [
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
                '{"modelProvider":"gemini"}',
                "--add-dir",
                "/data/workspaces/extra",
            ],
        )

    def test_default_options_are_omitted(self):
        command = AntigravityProvider().build_command(
            _request(
                options={
                    "mode": "default",
                    "effort": "default",
                    "model_provider": "default",
                    "skip_permissions": "false",
                    "sandbox": 0,
                    "disable_slash_commands": None,
                }
            )
        )
        self.assertEqual(command["argv"], BASE_ARGV)

    def test_dynamic_mcp_generates_workspace_plugin_temp_files(self):
        command = AntigravityProvider().build_command(
            _request(
                mcp_servers=[
                    {
                        "name": "tasknexus",
                        "transport": "http",
                        "url": "https://tn.example.com/mcp",
                        "headers": {
                            "Authorization": "Bearer secret-token",
                            "X-TaskNexus-MCP-Tools": "autotest_perf_*",
                        },
                    },
                    {
                        "name": "kb",
                        "transport": "http",
                        "url": "http://localhost/mcp",
                    },
                ]
            )
        )
        self.assertEqual(
            command["argv"],
            BASE_ARGV
            + [
                "--settings",
                json.dumps(
                    {
                        "permissions": {
                            "allow": [
                                "mcp(__tasknexus_dynamic_mcp___tasknexus/*)",
                                "mcp(tasknexus/*)",
                                "mcp(__tasknexus_dynamic_mcp___kb/*)",
                                "mcp(kb/*)",
                            ]
                        }
                    },
                    separators=(",", ":"),
                ),
            ],
        )
        temp_files = command.get("temp_files") or []
        self.assertEqual(len(temp_files), 2)
        by_path = {item["rel_path"]: item for item in temp_files}
        plugin_file = by_path[".agents/plugins/__tasknexus_dynamic_mcp__/plugin.json"]
        mcp_file = by_path[".agents/plugins/__tasknexus_dynamic_mcp__/mcp_config.json"]
        self.assertEqual(plugin_file["scope"], "workspace")
        self.assertEqual(plugin_file["mode"], "0600")
        self.assertEqual(json.loads(plugin_file["content"]), {"name": "__tasknexus_dynamic_mcp__"})
        self.assertEqual(mcp_file["scope"], "workspace")
        self.assertEqual(mcp_file["mode"], "0600")
        self.assertEqual(
            json.loads(mcp_file["content"]),
            {
                "mcpServers": {
                    "tasknexus": {
                        "serverUrl": "https://tn.example.com/mcp",
                        "disabled": False,
                        "headers": {
                            "Authorization": "Bearer secret-token",
                            "X-TaskNexus-MCP-Tools": "autotest_perf_*",
                        },
                    },
                    "kb": {
                        "serverUrl": "http://localhost/mcp",
                        "disabled": False,
                    },
                }
            },
        )
        plain_command = AntigravityProvider().build_command(_request())
        self.assertNotIn("temp_files", plain_command)

    def test_dynamic_mcp_merges_with_gemini_model_provider_settings(self):
        command = AntigravityProvider().build_command(
            _request(
                options={"model_provider": "gemini"},
                mcp_servers=[{"name": "tasknexus", "transport": "http", "url": "https://tn.example.com/mcp"}],
            )
        )
        settings_index = command["argv"].index("--settings")
        self.assertEqual(
            json.loads(command["argv"][settings_index + 1]),
            {
                "permissions": {
                    "allow": [
                        "mcp(__tasknexus_dynamic_mcp___tasknexus/*)",
                        "mcp(tasknexus/*)",
                    ]
                },
                "modelProvider": "gemini",
            },
        )

    def test_allowed_commands_in_plan_mode_denies_write_and_rejects_wildcards(self):
        provider = AntigravityProvider()
        command = provider.build_command(
            _request(
                options={
                    "mode": "plan",
                    "sandbox": True,
                    "allowed_commands": "python3, git log, python3, rg",
                },
                mcp_servers=[{"name": "tasknexus", "transport": "http", "url": "https://tn.example.com/mcp"}],
            )
        )
        self.assertIn("--sandbox", command["argv"])
        settings_index = command["argv"].index("--settings")
        self.assertEqual(
            json.loads(command["argv"][settings_index + 1]),
            {
                "permissions": {
                    "allow": [
                        "mcp(__tasknexus_dynamic_mcp___tasknexus/*)",
                        "mcp(tasknexus/*)",
                        "command(python3)",
                        "command(git log)",
                        "command(rg)",
                    ],
                    "deny": ["write_file(*)"],
                }
            },
        )
        for bad_commands in ("*", "python3 *", "python3;rm", "python3\nid", {"a": 1}):
            with self.assertRaises(ValueError):
                provider.build_command(_request(options={"allowed_commands": bad_commands}))

    def test_sandbox_wildcard_allowed_commands_adds_destructive_deny_rules(self):
        provider = AntigravityProvider()
        command = provider.build_command(
            _request(
                options={
                    "mode": "plan",
                    "sandbox": True,
                    "allowed_commands": "*",
                },
                mcp_servers=[{"name": "tasknexus", "transport": "http", "url": "https://tn.example.com/mcp"}],
            )
        )
        self.assertIn("--sandbox", command["argv"])
        settings = json.loads(command["argv"][command["argv"].index("--settings") + 1])
        self.assertIn("command(*)", settings["permissions"]["allow"])
        self.assertIn("write_file(*)", settings["permissions"]["deny"])
        self.assertIn("command(rm)", settings["permissions"]["deny"])
        self.assertIn("command(git push)", settings["permissions"]["deny"])
        with self.assertRaises(ValueError):
            provider.build_command(_request(options={"sandbox": False, "allowed_commands": "*"}))

    def test_denied_actions_with_empty_response_emits_error(self):
        events, _ = _parse_lines(
            [
                json.dumps(
                    {
                        "event": "result",
                        "result": {
                            "conversation_id": FIRST_SESSION_ID,
                            "status": "SUCCESS",
                            "response": "",
                            "denied_actions": [{"action": "mcp", "display_name": "McpTool"}],
                        },
                    }
                )
            ]
        )
        errors = _events_of(events, "error")
        self.assertEqual(len(errors), 1)
        self.assertIn("McpTool", errors[0]["message"])

    def test_invalid_inputs_rejected(self):
        provider = AntigravityProvider()
        invalid_cases = [
            {"options": "auto"},
            {"options": {"mode": "yolo"}},
            {"options": {"effort": "ultra"}},
            {"options": {"model_provider": "openai"}},
            {"options": {"skip_permissions": "maybe"}},
            {"options": {"sandbox": 2}},
            {"options": {"disable_slash_commands": []}},
            {"extra_args": "--sandbox"},
            {"model": "--dangerously-skip-permissions"},
            {"model": "gemini-4\n--sandbox"},
            {"native_session_id": "-1"},
            {"native_session_id": "abc def"},
        ]
        for overrides in invalid_cases:
            with self.assertRaises(ValueError, msg=repr(overrides)):
                provider.build_command(_request(**overrides))


class ModelDiscoveryTests(unittest.TestCase):
    def test_parse_models_output_from_fixture(self):
        stdout = (FIXTURES / "models_output.txt").read_text(encoding="utf-8")
        models = AntigravityProvider().parse_models_output(stdout)
        self.assertEqual(
            models,
            [
                "gemini-4-neon-high",
                "gemini-4-neon-xhigh",
                "gemini-4-carbon-high",
                "gemini-4-hydrogen-high",
                "claude-opus-5-5-high",
                "claude-sonnet-5-5-high",
            ],
        )

    def test_parse_models_output_strips_ansi_and_deduplicates(self):
        stdout = "\x1b[32mgemini-4-neon-high\x1b[0m\tGemini 4 Neon\ngemini-4-neon-high   Duplicate\n"
        self.assertEqual(AntigravityProvider().parse_models_output(stdout), ["gemini-4-neon-high"])

    def test_list_models_returns_empty_for_default_provider(self):
        models = AntigravityProvider().list_models({"env": {"GEMINI_API_KEY": "secret"}, "options": {}})
        self.assertEqual(models, [])

    def test_list_models_requires_api_key_when_gemini_provider_selected(self):
        with self.assertRaises(ValueError):
            AntigravityProvider().list_models({"env": {}, "options": {"model_provider": "gemini"}})

    def test_list_models_queries_gemini_endpoint_when_enabled(self):
        body = json.dumps(
            {
                "models": [
                    {"name": "models/gemini-2.5-pro", "supportedGenerationMethods": ["generateContent"]},
                    {"name": "models/text-embedding-004", "supportedGenerationMethods": ["embedContent"]},
                    {"name": "models/gemini-2.5-flash", "supportedGenerationMethods": ["generateContent"]},
                ]
            }
        ).encode("utf-8")

        class _FakeResponse:
            def __enter__(self):
                return self

            def __exit__(self, exc_type, exc_val, exc_tb):
                return False

            def read(self):
                return body

        with mock.patch("urllib.request.urlopen", return_value=_FakeResponse()) as mocked_open:
            models = AntigravityProvider().list_models(
                {
                    "env": {
                        "GEMINI_API_KEY": "test-key",
                        "GOOGLE_GEMINI_BASE_URL": "https://proxy.example.com/",
                    },
                    "options": {"model_provider": "gemini"},
                }
            )
        self.assertEqual(models, ["gemini-2.5-pro", "gemini-2.5-flash"])
        called_request = mocked_open.call_args[0][0]
        self.assertEqual(called_request.full_url, "https://proxy.example.com/v1beta/models?key=test-key")


class ParseEventTests(unittest.TestCase):
    def test_first_turn_fixture(self):
        events, state = _parse_fixture("doc_first_turn.jsonl")
        self.assertEqual(_events_of(events, "session"), [{"type": "session", "native_session_id": FIRST_SESSION_ID}])
        self.assertEqual(state["session_id"], FIRST_SESSION_ID)
        self.assertEqual(_joined_text(events, "delta"), "apple\n")
        self.assertEqual(_events_of(events, "message"), [{"type": "message", "text": "apple\n"}])
        self.assertEqual(
            _events_of(events, "usage"),
            [
                {
                    "type": "usage",
                    "input_tokens": 30384,
                    "output_tokens": 4,
                    "cache_read_tokens": 0,
                    "duration_ms": 1428,
                }
            ],
        )

    def test_resume_fixture_totals_cached_and_uncached_input(self):
        events, _ = _parse_fixture("doc_resume.jsonl")
        self.assertEqual(_events_of(events, "session"), [{"type": "session", "native_session_id": FIRST_SESSION_ID}])
        self.assertEqual(_joined_text(events, "delta"), "apple\n")
        self.assertEqual(
            _events_of(events, "usage"),
            [
                {
                    "type": "usage",
                    "input_tokens": 30492,
                    "output_tokens": 4,
                    "cache_read_tokens": 30214,
                    "duration_ms": 950,
                }
            ],
        )

    def test_tool_call_fixture_and_segment_separator(self):
        events, _ = _parse_fixture("doc_tool_call.jsonl")
        self.assertEqual(_events_of(events, "session"), [{"type": "session", "native_session_id": TOOL_SESSION_ID}])
        self.assertEqual(_joined_text(events, "delta"), "正在执行命令。\n\n输出为 hello_headless_demo。")
        self.assertEqual(
            _events_of(events, "tool_call"),
            [
                {
                    "type": "tool_call",
                    "id": "step-4",
                    "name": "run_command",
                    "input": {"CommandLine": "echo hello_headless_demo"},
                }
            ],
        )
        self.assertEqual(
            _events_of(events, "tool_result"),
            [
                {
                    "type": "tool_result",
                    "id": "step-4",
                    "output": "hello_headless_demo\r\n",
                    "is_error": False,
                }
            ],
        )
        self.assertEqual(
            _events_of(events, "usage"),
            [
                {
                    "type": "usage",
                    "input_tokens": 18531,
                    "output_tokens": 589,
                    "cache_read_tokens": 8113,
                    "duration_ms": 6880,
                }
            ],
        )

    def test_active_then_done_tool_deduplicated_and_error_captured(self):
        lines = [
            json.dumps(
                {
                    "event": "step_update",
                    "step_update": {
                        "conversation_id": "conv-1",
                        "step_index": 1,
                        "state": "ACTIVE",
                        "step_type": "tool",
                        "tool_name": "run_command",
                        "tool_info": {"name": "run_command", "parameters": {"CommandLine": "false"}},
                    },
                }
            ),
            json.dumps(
                {
                    "event": "step_update",
                    "step_update": {
                        "conversation_id": "conv-1",
                        "step_index": 1,
                        "state": "DONE",
                        "step_type": "tool",
                        "tool_name": "run_command",
                        "tool_info": {
                            "name": "run_command",
                            "parameters": {"CommandLine": "false"},
                            "output": "",
                            "error": {"type": "permission_denied", "message": "需要确认"},
                        },
                    },
                }
            ),
        ]
        events, _ = _parse_lines(lines)
        self.assertEqual(len(_events_of(events, "tool_call")), 1)
        self.assertEqual(
            _events_of(events, "tool_result"),
            [{"type": "tool_result", "id": "step-1", "output": "permission_denied: 需要确认", "is_error": True}],
        )

    def test_thinking_delta_and_subagent_step(self):
        lines = [
            json.dumps(
                {
                    "event": "step_update",
                    "step_update": {
                        "step_index": 1,
                        "state": "ACTIVE",
                        "step_type": "agent_response",
                        "thinking_delta": "先分析一下",
                    },
                }
            ),
            json.dumps(
                {
                    "event": "step_update",
                    "step_update": {
                        "step_index": 2,
                        "state": "DONE",
                        "step_type": "subagent",
                        "subagent_info": {"subagents": [{"type_name": "research", "role": "Explorer"}]},
                    },
                }
            ),
        ]
        events, _ = _parse_lines(lines)
        self.assertEqual(_events_of(events, "thought"), [{"type": "thought", "text": "先分析一下"}])
        self.assertEqual(len(_events_of(events, "tool_call")), 1)
        self.assertEqual(len(_events_of(events, "tool_result")), 1)

    def test_invalid_model_error_fixture_and_finalize_dedup(self):
        provider = AntigravityProvider()
        events, state = _parse_fixture("invalid_model_error.jsonl")
        error_events = _events_of(events, "error")
        self.assertEqual(len(error_events), 1)
        self.assertIn("__probe_invalid__", error_events[0]["message"])
        self.assertEqual(provider.finalize(1, "ignored stderr", state), [])

    def test_finalize_uses_stderr_on_nonzero_exit(self):
        provider = AntigravityProvider()
        state = provider.create_parse_state()
        stderr = (FIXTURES / "missing_api_key.stderr.txt").read_text(encoding="utf-8")
        events = provider.finalize(1, stderr, state)
        self.assertEqual(len(events), 1)
        self.assertEqual(events[0]["type"], "error")
        self.assertIn("GEMINI_API_KEY", events[0]["message"])
        self.assertEqual(provider.finalize(0, stderr, provider.create_parse_state()), [])

    def test_invalid_lines_ignored_without_raising(self):
        provider = AntigravityProvider()
        state = provider.create_parse_state()
        for bad_line in ("", "   ", "not json", "[]", "123", '{"event": "unknown"}', '{"event": "step_update", "step_update": 42}'):
            self.assertEqual(provider.parse_stdout_line(bad_line, state), [])


class AuthTests(unittest.TestCase):
    def test_auth_metadata_and_commands(self):
        provider = AntigravityProvider()
        auth = provider.get_metadata()["auth"]
        self.assertEqual(auth["modes"], ["browser_oauth", "adc", "api_key"])
        self.assertTrue(auth["browser_login"]["supported"])
        self.assertEqual(auth["browser_login"]["flow"], "browser_code")
        self.assertEqual(
            provider.build_auth_login_command("agy"),
            {"argv": ["agy", "login", "--no-browser"], "use_pty": True, "flow": "browser_code"},
        )
        self.assertEqual(provider.build_auth_status_command("agy"), ["agy", "login", "--status"])
        self.assertEqual(provider.build_auth_logout_command("agy"), ["agy", "logout"])

    def test_parse_auth_output_and_status(self):
        provider = AntigravityProvider()
        parsed = provider.parse_auth_output(
            "Open this URL in your browser:\nhttps://accounts.google.com/o/oauth2/auth?client_id=abc\nEnter authorization code: "
        )
        self.assertEqual(parsed["auth_url"], "https://accounts.google.com/o/oauth2/auth?client_id=abc")
        self.assertTrue(parsed["needs_input"])
        legacy = provider.parse_auth_output('Error: unexpected argument "login".')
        self.assertIn("版本过旧", legacy["hint"])
        status_ok = provider.parse_auth_status(0, "Signed in as user@gmail.com", "")
        self.assertTrue(status_ok["logged_in"])
        self.assertEqual(status_ok["account"], "user@gmail.com")
        status_legacy = provider.parse_auth_status(2, "", 'Error: unexpected argument "login".')
        self.assertFalse(status_legacy["logged_in"])
        self.assertIn("版本过旧", status_legacy["error"])


class ModuleProviderTests(unittest.TestCase):
    def test_set_module_version_and_after_save(self):
        import importlib
        import sys
        import types

        stored = {}

        class FakeRecord:
            def __init__(self, config):
                self.config = config

        class FakeManager:
            def filter(self, plugin_id):
                record = FakeRecord(dict(stored[plugin_id])) if plugin_id in stored else None
                return mock.Mock(first=lambda: record)

            def update_or_create(self, plugin_id, defaults):
                stored[plugin_id] = dict(defaults["config"])
                return FakeRecord(dict(stored[plugin_id])), True

        fake_models = types.ModuleType("plugin_system.models")
        fake_models.PluginGlobalConfig = types.SimpleNamespace(objects=FakeManager())
        fake_modules = mock.Mock()
        fake_modules.list_agents.return_value = [
            {"id": 1, "status": "ONLINE", "features": ["ai"]},
            {"id": 2, "status": "OFFLINE", "features": ["ai"]},
        ]
        fake_services = types.ModuleType("plugin_system.sdk.services")
        fake_services.get_service = lambda name: fake_modules if name == "client_agent.modules" else None

        patches = {
            "plugin_system.models": fake_models,
            "plugin_system.sdk.services": fake_services,
        }
        stubbed_base = "plugin_system.base" not in sys.modules
        if stubbed_base:
            class FakeHandler:
                def normalize_config(self, value):
                    return dict(value)

            fake_base = types.ModuleType("plugin_system.base")
            fake_base.PluginGlobalConfigHandler = FakeHandler
            fake_base.TaskNexusPlugin = object
            patches["plugin_system"] = types.ModuleType("plugin_system")
            patches["plugin_system.base"] = fake_base
            patches["plugin_system.sdk"] = types.ModuleType("plugin_system.sdk")

        module_name = f"{__package__}.plugin"
        try:
            with mock.patch.dict(sys.modules, patches):
                plugin_module = importlib.import_module(module_name)
                provider = plugin_module.AntigravityModuleProvider()
                self.assertEqual(provider.set_module_version(plugin_module.MODULE_ID, "1.2.3"), "1.2.3")
                self.assertEqual(stored[plugin_module.PLUGIN_ID], {"cli_version": "1.2.3"})
                self.assertEqual(plugin_module.load_cli_version(), "1.2.3")
                fake_modules.list_agents.assert_called_once_with(feature="ai")
                fake_modules.trigger_sync.assert_called_once_with(1)

                fake_modules.trigger_sync.reset_mock()
                self.assertEqual(provider.set_module_version(plugin_module.MODULE_ID, ""), "")
                self.assertEqual(stored[plugin_module.PLUGIN_ID], {"cli_version": ""})
                fake_modules.trigger_sync.assert_called_once_with(1)

                with self.assertRaises(ValueError):
                    provider.set_module_version("ai.unknown", "1.2.3")
                with self.assertRaises(ValueError):
                    provider.set_module_version(plugin_module.MODULE_ID, "bad version!")
        finally:
            if stubbed_base:
                sys.modules.pop(module_name, None)


if __name__ == "__main__":
    unittest.main()
