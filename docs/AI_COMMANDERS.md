# Optional model commanders

In single-player, open **配置额外人机** then **配置各席 AI 模型**.
Select each seat and cycle its provider. Local AI is the default. For a
compatible service, enter the full HTTPS Chat Completions endpoint, model
name and API key. Desktop fields support select-all and paste using Ctrl or
Command. The clear buttons remove individual values.

DeepSeek is prefilled with its compatible endpoint and model name. For
Qwen, use the complete endpoint shown in your Model Studio workspace and
check the model name for your region. Other compatible providers can be
configured manually.

Keys stay in process memory and are never included in saved matches or LAN
messages. Each configured seat can make up to 20 requests per match, at
least 30 seconds apart. Requests may incur provider charges. Only that
seat's visible information is sent. Calls run outside the simulation loop.
The game validates and limits returned commands. Failed, invalid or empty
responses and exhausted budgets return control to the local commander.

This feature currently applies to single-player. LAN remains a two-seat
lockstep mode with deterministic local AI behavior. Mobile text entry and
real provider connections still require device testing. Browser/Wasm
network commanders are not enabled.

Provider documentation
- https://api-docs.deepseek.com/api/create-chat-completion/
- https://help.aliyun.com/zh/model-studio/qwen-api-via-openai-chat-completions
