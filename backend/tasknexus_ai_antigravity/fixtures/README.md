# Antigravity CLI 测试 Fixtures

- `doc_first_turn.jsonl`：来自官方文档 `headless.md` 的单轮流式输出样例（含 `ACTIVE` 与 `DONE` 分片 `text_delta`）。
- `doc_resume.jsonl`：来自官方文档 `headless.md` 的续聊输出样例（`cache_read_tokens > input_tokens`，用于验证总输入 token 口径）。
- `doc_tool_call.jsonl`：来自官方文档 `headless.md` 的工具调用样例（`run_command`）。
- `invalid_model_error.jsonl`：本机 `agy 1.5.14` 传入未知 `--model` 时的真实 stdout 输出。
- `missing_api_key.stderr.txt`：本机 `agy 1.5.14` 启用 `--settings '{"modelProvider":"gemini"}'` 且未设 `GEMINI_API_KEY` 时的真实 stderr 输出。
- `models_output.txt`：本机 `agy 1.5.14` 执行 `agy models` 的真实 stdout 输出。
